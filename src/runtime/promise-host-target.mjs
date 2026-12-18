function linuxTarget(arch, glibc) {
  if (typeof glibc !== 'boolean' || !['arm64','x64'].includes(arch)) return null;
  if (arch==='arm64' && !glibc) return null;
  return `linux-${arch}-${glibc?'gnu':'musl'}`;
}
export function targetFor({platform,arch,glibc}) {
  if (platform==='darwin' && ['arm64','x64'].includes(arch)) return `darwin-${arch}`;
  if (platform==='win32' && arch==='x64') return 'win32-x64-msvc';
  return platform==='linux'?linuxTarget(arch,glibc):null;
}
export function processTarget(process) {
  const {platform,arch}=process;
  let glibc;
  if(platform==='linux') {
    const report=process.report?.getReport?.();
    if(report?.header)glibc=typeof report.header.glibcVersionRuntime==='string';
  }
  return targetFor({platform,arch,glibc});
}
