import vm from 'node:vm';
const foreign=vm.runInNewContext('Array.prototype');
for(const key of ['keys','values','entries','forEach',Symbol.iterator]) Array.prototype[key]=foreign[key];
