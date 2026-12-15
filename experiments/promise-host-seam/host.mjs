import {processTarget} from './target.mjs';
// Proof only. No package entry imports this module.
let createRequire, hostProcess, fileURLToPath;
try {
  ({createRequire} = await import('node:module'));
  ({default:hostProcess} = await import('node:process'));
  ({fileURLToPath} = await import('node:url'));
} catch { /* Non-Node hosts have no native seam. */ }

export function loadPromiseHost() {
  if (!createRequire || !hostProcess) return {available:false, reason:'non-node-host'};
  const {versions} = hostProcess;
  const target=processTarget(hostProcess);
  if(!target)return {available:false,reason:'unsupported-native-target'};
  if (!/^[0-9]+$/.test(versions.modules ?? '')) return {available:false, reason:'unknown-node-abi'};
  const path = new URL(`./payloads/promise-host.node-v${versions.modules}.${target}.node`, import.meta.url);
  let binding;
  try { binding = createRequire(import.meta.url)(fileURLToPath(path)); }
  catch (error) { return {available:false, reason:'native-payload-unavailable', code:error.code}; }
  if (binding.apiVersion !== 1 || binding.nodeModuleVersion !== Number(versions.modules) ||
      binding.speciesFree !== true || typeof binding.attach !== 'function') {
    return {available:false, reason:'species-free-api-unavailable'};
  }
  const attach = binding.attach;
  return {available:true, backend:'public-v8-promise-then', react:attach};
}
