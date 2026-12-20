// SPDX-License-Identifier: LicenseRef-ITex-1.0.0
// See LICENSE_SCOPE.md for the scope of this licensing designation.
import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { copyFileSync, cpSync, existsSync, mkdirSync, readFileSync, readdirSync, realpathSync, writeFileSync } from 'node:fs';
import { basename, dirname, join, relative, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { nativeInventory } from './generate-native-inventory.mjs';
import { writeModelLicenseInventory } from './generate-model-license-inventory.mjs';

const root = fileURLToPath(new URL('../', import.meta.url));
const desktop = join(root, 'desktop');
const cargoDir = join(desktop, 'src-tauri');
const fallbackDir = join(root, 'docs', 'licenses', 'portable-fallback');
const output = process.argv[2] && resolve(process.argv[2]);
if (!output) throw new Error('Usage: node scripts/generate-portable-notices.mjs <empty-output-directory>');
mkdirSync(output, { recursive: true });
if (readdirSync(output).length) throw new Error(`Notices output must be empty: ${output}`);

const readJson = (file) => JSON.parse(readFileSync(file, 'utf8'));
const digest = (bytes) => createHash('sha256').update(bytes).digest('hex');
const slash = (path) => path.replaceAll('\\', '/');
const writeJson = (file, value) => writeFileSync(file, `${JSON.stringify(value, null, 2)}\n`);
const commit = execFileSync('git', ['rev-parse', 'HEAD'], { cwd: root, encoding: 'utf8' }).trim();
const cargo = JSON.parse(execFileSync('cargo', [
  'metadata', '--locked', '--format-version', '1', '--filter-platform', 'x86_64-pc-windows-msvc',
  '--features', 'gpu-vulkan',
], { cwd: cargoDir, encoding: 'utf8', maxBuffer: 32 * 1024 * 1024 }));
const fallback = readJson(join(fallbackDir, 'sources.json'));

function safeCopy(from, to) {
  mkdirSync(dirname(to), { recursive: true });
  copyFileSync(from, to);
}

function noticeFiles(directory, recursive = true) {
  const files = [];
  function visit(current, inLicenses = false) {
    for (const entry of readdirSync(current, { withFileTypes: true })) {
      const path = join(current, entry.name);
      if (entry.isDirectory()) {
        if (recursive && !['.git', 'target', 'node_modules'].includes(entry.name)) {
          visit(path, inLicenses || /^licenses$/i.test(entry.name));
        }
      } else if (entry.isFile() && (inLicenses || /^(licen[cs]e|copying|notice|copyright|unlicense|authors|patents)([-_.].*|$)/i.test(entry.name))) {
        files.push(path);
      }
    }
  }
  visit(directory);
  return files.sort();
}

function copyPackageNotices(directory, destination, files) {
  return [...new Set(files)].map((file) => {
    const name = relative(directory, file);
    if (name.startsWith('..')) throw new Error(`Notice outside package: ${file}`);
    const target = join(destination, name);
    safeCopy(file, target);
    return slash(relative(output, target));
  });
}

function copyFallback(file, destination) {
  const source = fallback[file];
  if (!source) throw new Error(`Unrecorded fallback license: ${file}`);
  const from = join(fallbackDir, file);
  if (digest(readFileSync(from)) !== source.sha256) throw new Error(`Modified fallback license: ${file}`);
  const target = join(destination, file);
  safeCopy(from, target);
  return slash(relative(output, target));
}

const rustPackages = [];
for (const pkg of cargo.packages.filter((pkg) => pkg.source).sort((a, b) => a.name.localeCompare(b.name) || a.version.localeCompare(b.version))) {
  const key = `${pkg.name}-${pkg.version}`;
  if (!pkg.license && !pkg.license_file) throw new Error(`Unknown license: ${key}`);
  const directory = dirname(pkg.manifest_path);
  const destination = join(output, 'rust', key);
  const files = noticeFiles(directory);
  if (pkg.license_file) {
    const license = resolve(directory, pkg.license_file);
    if (!existsSync(license)) throw new Error(`Missing declared license: ${key}`);
    if (!files.includes(license)) files.push(license);
  }
  const notices = copyPackageNotices(directory, destination, files);
  for (const name of Object.keys(fallback).filter((file) => file.startsWith(`${key}-`))) {
    notices.push(copyFallback(name, destination));
  }
  // These two packages declare the license but their published sources have no
  // complete standalone license file. Preserve their original notices/readme
  // or MPL source headers, with the corresponding standard license text.
  if (key === 'realfft-3.5.0') {
    notices.push(copyFallback('MIT-standard.txt', destination));
    for (const name of ['README.md', 'Cargo.toml.orig']) {
      safeCopy(join(directory, name), join(destination, name));
      notices.push(slash(relative(output, join(destination, name))));
    }
  }
  if (key === 'selectors-0.38.0') notices.push(copyFallback('MPL-2.0-standard.txt', destination));
  if (key === 'earshot-1.2.1') {
    // Its FFT module has a separate author notice in the source.
    const text = readFileSync(join(directory, 'src', 'fft', 'mod.rs'), 'utf8');
    const header = text.split(/\r?\n/).filter((line) => /copyright|license/i.test(line) && line.startsWith('//!')).join('\n');
    if (!header.includes('Jan Teske')) throw new Error('Review earshot FFT attribution');
    const target = join(destination, 'FFT-NOTICE.txt');
    writeFileSync(target, `${header}\n`);
    notices.push(slash(relative(output, target)), copyFallback('MIT-standard.txt', destination));
  }
  if (!notices.length) throw new Error(`No distributable license notices found for ${key}; review the package`);
  const entry = { name: pkg.name, version: pkg.version, license: pkg.license, authors: pkg.authors, source: pkg.source, repository: pkg.repository, notices };
  if (pkg.license?.includes('MPL-2.0')) {
    const sourcePath = join(output, 'sources', key);
    cpSync(directory, sourcePath, { recursive: true, filter: (path) => !['.cargo-ok', '.git', 'target'].includes(basename(path)) });
    entry.correspondingSource = slash(relative(output, sourcePath));
    if (key === 'selectors-0.38.0') safeCopy(join(fallbackDir, 'MPL-2.0-standard.txt'), join(sourcePath, 'LICENSE-MPL-2.0.txt'));
  }
  if (key === 'webview2-com-sys-0.39.1') {
    const loader = join(directory, 'x64', 'WebView2LoaderStatic.lib');
    if (digest(readFileSync(loader)) !== '89c6b872783b8f6c3cedbff618adb42082d455c615453ae10cfc753f1e8f25d8') {
      throw new Error('Review the Microsoft WebView2 Loader version and license');
    }
    const nativeDir = join(output, 'native');
    entry.notices.push(copyFallback('Microsoft-WebView2-1.0.3800.47-LICENSE.txt', nativeDir));
    entry.notices.push(copyFallback('Microsoft-WebView2-1.0.3800.47-NOTICE.txt', nativeDir));
  } else if (pkg.name === 'webview2-com-sys') {
    throw new Error(`Review the Microsoft WebView2 Loader included by ${key}`);
  }
  rustPackages.push(entry);
}

function installedPackage(from, name) {
  for (let directory = from; ; directory = dirname(directory)) {
    const path = join(directory, 'node_modules', ...name.split('/'));
    if (existsSync(join(path, 'package.json'))) return realpathSync(path);
    if (dirname(directory) === directory) return undefined;
  }
}

const npmPackages = [];
const visited = new Set();
function visitNpm(from, name, optional = false, traverse = true) {
  const directory = installedPackage(from, name);
  if (!directory && optional) return;
  if (!directory) throw new Error(`Missing installed npm dependency: ${name}`);
  if (visited.has(directory)) return;
  visited.add(directory);
  const pkg = readJson(join(directory, 'package.json'));
  const destination = join(output, 'npm', ...pkg.name.split('/'), pkg.version);
  const notices = copyPackageNotices(directory, destination, noticeFiles(directory, false));
  if (!pkg.license || !notices.length) throw new Error(`Missing npm license: ${pkg.name}@${pkg.version}`);
  npmPackages.push({ name: pkg.name, version: pkg.version, license: pkg.license, notices });
  if (traverse) {
    for (const name of Object.keys(pkg.dependencies ?? {})) visitNpm(directory, name, Object.hasOwn(pkg.optionalDependencies ?? {}, name));
    for (const name of Object.keys(pkg.optionalDependencies ?? {})) visitNpm(directory, name, true);
    for (const name of Object.keys(pkg.peerDependencies ?? {})) visitNpm(directory, name, pkg.peerDependenciesMeta?.[name]?.optional ?? false);
  }
}
const manifest = readJson(join(desktop, 'package.json'));
for (const name of Object.keys(manifest.dependencies)) visitNpm(desktop, name);
// Vite's output can contain generated runtime helpers.
visitNpm(desktop, 'vite', false, false);

const eigenUrl = 'https://gitlab.com/libeigen/eigen/-/archive/5.0.1/eigen-5.0.1.tar.gz';
const eigenSha = 'e9c326dc8c05cd1e044c71f30f1b2e34a6161a3b6ecf445d56b53ff1669e3dec';
const eigenArchive = process.env.TYPEE_EIGEN_SOURCE_ARCHIVE;
let eigenBytes;
if (eigenArchive) eigenBytes = readFileSync(eigenArchive);
else {
  for (let attempt = 1; attempt <= 3; attempt++) {
    try {
      const response = await fetch(eigenUrl, { signal: AbortSignal.timeout(120_000) });
      if (!response.ok) throw new Error(`Eigen source download failed: ${response.status}`);
      eigenBytes = Buffer.from(await response.arrayBuffer());
      break;
    } catch (error) {
      if (attempt === 3) throw error;
      console.warn(`Eigen source download attempt ${attempt} failed: ${error.message}`);
      await new Promise((resolve) => setTimeout(resolve, attempt * 2000));
    }
  }
}
if (digest(eigenBytes) !== eigenSha) throw new Error('Eigen source archive SHA-256 mismatch');
const eigenPath = join(output, 'sources', 'eigen-5.0.1.tar.gz');
mkdirSync(dirname(eigenPath), { recursive: true });
writeFileSync(eigenPath, eigenBytes);

const native = nativeInventory(
  readFileSync(join(cargoDir, 'Cargo.lock'), 'utf8'),
  readFileSync(join(root, 'scripts', 'sherpa-runtime.lock'), 'utf8'),
  readJson(join(root, 'scripts', 'native-components.json')),
);
native.sourceCommit = commit;
native.archives = native.archives.filter((archive) => archive.target === 'win-x64-shared');
native.eigen = { version: '5.0.1', license: 'MPL-2.0 and other notices in source', source: eigenUrl, sha256: eigenSha, correspondingSource: slash(relative(output, eigenPath)) };
native.webview2Loader = { version: '1.0.3800.47', license: 'BSD-3-Clause and separate notices', source: 'https://www.nuget.org/packages/Microsoft.Web.WebView2/1.0.3800.47' };
const nativeDir = join(output, 'native');
copyFallback('sherpa-onnx-sys-1.13.8-LICENSE.txt', nativeDir);
writeJson(join(output, 'native-components.json'), native);

const models = writeModelLicenseInventory(join(output, 'model-license-inventory.json'));

writeFileSync(join(output, 'SOURCE-ACCESS.md'), `# Source and notices / Исходные материалы и уведомления\n\n` +
  `Typee source at the packaged commit / Исходники Typee на коммите сборки — https://github.com/Tevkanbot/Typee/tree/${commit}\n\n` +
  `The original MIT, ITex and scope notice accompany this ZIP. See NOTICE-INDEX.json for the applicable package texts and origins. The sources directory includes the Windows Cargo packages declared under MPL 2.0 and the hash-verified Eigen 5.0.1 archive. These sources remain available under their original terms. Extract the corresponding package directory or archive freely. The native inventory and GIGAAM-RUNTIME-LICENSE.txt identify the Sherpa/ONNX and GigaAM components.\n\n` +
  `Исходная MIT, ITex и уведомление об области действия прилагаются к ZIP. В NOTICE-INDEX.json представлены тексты и происхождение пакетов. Каталог sources содержит исходные пакеты Windows Cargo с лицензией MPL 2.0 и архив Eigen 5.0.1 с проверенной контрольной суммой. Их можно свободно извлекать на условиях исходных лицензий. Нативный инвентарь и GIGAAM-RUNTIME-LICENSE.txt определяют компоненты Sherpa/ONNX и GigaAM.\n\n` +
  `See model-license-inventory.json for each downloadable model file, exact revision and licensing evidence; the weights are not embedded. Downloaded speech models and the separately installed WebView2 Runtime have their own licensing terms.\n\n` +
  `В model-license-inventory.json перечислены скачиваемые файлы моделей, точные ревизии и сведения о лицензиях; веса не встроены в сборку. Загружаемые модели речи и отдельно установленный WebView2 Runtime имеют собственные лицензионные условия.\n`);

function manifestFiles(directory) {
  const files = [];
  for (const entry of readdirSync(directory, { withFileTypes: true })) {
    const path = join(directory, entry.name);
    if (entry.isDirectory()) files.push(...manifestFiles(path));
    else if (entry.isFile()) files.push({ path: slash(relative(output, path)), sha256: digest(readFileSync(path)) });
    else throw new Error(`Unexpected non-file in notices: ${path}`);
  }
  return files;
}
writeJson(join(output, 'NOTICE-INDEX.json'), {
  commit, scope: 'Windows Cargo graph including build/dev and GPU-feature packages as a conservative superset, installed npm production graph, and identified native components. Not an extracted binary SBOM. / Консервативный граф Windows Cargo, npm production и установленных нативных компонентов. Это не SBOM, извлечённый из бинарников.',
  rustPackages, npmPackages, fallbackOrigins: fallback,
  files: manifestFiles(output).sort((a, b) => a.path.localeCompare(b.path)),
});
console.log(`Portable notices: ${rustPackages.length} Rust packages, ${npmPackages.length} npm packages, ${models.artifacts.length} model artifact records.`);
