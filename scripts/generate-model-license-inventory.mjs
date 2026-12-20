// SPDX-License-Identifier: LicenseRef-ITex-1.0.0
// See LICENSE_SCOPE.md for the scope of this licensing designation.
import { createHash } from 'node:crypto';
import { readFileSync, writeFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';

const root = fileURLToPath(new URL('../', import.meta.url));
const catalogPath = 'desktop/src-tauri/src/model.rs';
const evidence = 'docs/licenses/model-license-sources.json';

// The Rust manifest is the source of truth for the artifact identity. The
// separate review table captures licensing evidence and its limitations.
function artifactRows(body, kind) {
  const rows = [...body.matchAll(new RegExp(`\\b${kind} \\{([\\s\\S]*?)\\n\\s*\\},`, 'g'))];
  const entries = [];
  for (const [, row] of rows) {
    const name = row.match(/file_name:\s*"([^"\n]+)"/)?.[1];
    const urlField = row.match(/download_url:\s*(.*?)\s*,\s*expected_bytes:/s)?.[1];
    const bytes = row.match(/expected_bytes:\s*([\d_]+),/)?.[1];
    const sha256 = row.match(/sha256:\s*"([a-f0-9]{64})"/)?.[1];
    if (!name || !urlField || !bytes || !sha256) throw new Error(`Unrecognized ${kind}: ${row.trimStart().slice(0, 100)}`);
    let url;
    if (/^"[^"\n]+"$/.test(urlField)) url = urlField.slice(1, -1);
    else if (/^concat!\(\s*(?:"[^"\n]+"\s*,?\s*)+\)$/s.test(urlField)) {
      url = [...urlField.matchAll(/"([^"\n]+)"/g)].map((match) => match[1]).join('');
    } else throw new Error(`Unrecognized artifact URL: ${urlField}`);
    const match = url.match(/^https:\/\/huggingface\.co\/([^/]+\/[^/]+)\/resolve\/([a-f0-9]{40})\/(.+)$/);
    if (!match) throw new Error(`Model artifact needs an exact reviewed revision: ${url}`);
    const format = name.slice(name.lastIndexOf('.') + 1);
    const quantization = name.match(/(?:^|[.\-_])(int8|q[2-8]_[0-9]|fp16|f16|fp32)(?:[.\-_]|$)/i)?.[1]?.toLowerCase() ?? null;
    entries.push({
      file: name, url, bytes: Number(bytes.replaceAll('_', '')), sha256,
      repository: match[1], revision: match[2], remoteFile: match[3],
      format, quantizationLabel: quantization,
      publicId: row.match(/public_id:\s*"([^"\n]+)"/)?.[1],
      role: row.match(/role:\s*ArtifactRole::(\w+)/)?.[1] ?? 'Model',
    });
  }
  if (!rows.length) throw new Error(`No ${kind} artifacts found`);
  return entries;
}

export function modelLicenseInventory(catalog, sources) {
  const ids = new Map([...catalog.matchAll(/public_id:\s*"([^"\n]+)",\s+directory_name:[\s\S]{1,140}?artifacts:\s*(\w+_ARTIFACTS),/g)].map(([, id, name]) => [name, id]));
  const arrays = [...catalog.matchAll(/const (\w+_ARTIFACTS):\s*&\[BundleArtifactManifestEntry\]\s*=\s*&\[([\s\S]*?)\n\];/g)];
  if (arrays.length !== ids.size) throw new Error('Review bundle model IDs and artifact arrays');
  const artifacts = [];
  for (const [, name, body] of arrays) {
    const model = ids.get(name);
    if (!model) throw new Error(`No public model ID for ${name}`);
    for (const { publicId, ...artifact } of artifactRows(body, 'BundleArtifactManifestEntry')) {
      artifacts.push({ model, ...artifact });
    }
  }
  const whisper = catalog.match(/pub const MODEL_MANIFEST:\s*&\[ModelManifestEntry\]\s*=\s*&\[([\s\S]*?)\n\];/);
  if (!whisper) throw new Error('Whisper catalog not found');
  for (const { publicId, ...artifact } of artifactRows(whisper[1], 'ModelManifestEntry')) {
    if (!publicId) throw new Error('Missing Whisper model ID');
    artifacts.push({ model: publicId, ...artifact });
  }
  const declared = [...catalog.matchAll(/\bsha256:\s*"[a-f0-9]{64}"/g)].length;
  if (declared !== artifacts.length) throw new Error(`Artifact index is incomplete: ${artifacts.length}/${declared}`);
  for (const artifact of artifacts) {
    if (!sources[artifact.repository]) throw new Error(`Review model license provenance: ${artifact.repository}`);
    artifact.licenseEvidence = artifact.repository;
    artifact.pinnedModelCard = `https://huggingface.co/${artifact.repository}/tree/${artifact.revision}`;
  }
  const repositories = [...new Set(artifacts.map((artifact) => artifact.repository))].sort();
  return {
    catalog: catalogPath, catalogSha256: createHash('sha256').update(catalog).digest('hex'),
    scope: 'Download provenance and upstream licensing evidence; weights are not embedded in the portable distribution. Quantization labels come from file names, not an independent analysis of weights. Specific export redistribution rights require verification. / Происхождение загрузок и сведения об исходных лицензиях. Веса не входят в portable-дистрибутив. Обозначение квантизации извлечено из имени файла без независимого анализа весов. Право на распространение конкретного экспорта требует проверки.',
    sources: Object.fromEntries(repositories.map((name) => [name, sources[name]])), artifacts,
  };
}

export function writeModelLicenseInventory(output) {
  const catalog = readFileSync(resolve(root, catalogPath), 'utf8');
  const sources = JSON.parse(readFileSync(resolve(root, evidence), 'utf8'));
  const index = modelLicenseInventory(catalog, sources);
  writeFileSync(output, `${JSON.stringify(index, null, 2)}\n`);
  return index;
}

if (process.argv[1] && import.meta.url === pathToFileURL(resolve(process.argv[1])).href) {
  if (!process.argv[2]) throw new Error('Usage: node scripts/generate-model-license-inventory.mjs <output.json>');
  const index = writeModelLicenseInventory(resolve(process.argv[2]));
  console.log(`Model license inventory: ${index.artifacts.length} artifacts, ${Object.keys(index.sources).length} source repositories.`);
}
