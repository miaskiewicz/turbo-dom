export const CREATE_DOCUMENT = 'dom/nodes/DOMImplementation-createDocument.html';
export function validCreateDocument(file, resources) { return file !== CREATE_DOCUMENT || (resources[file] === 'fe6561433c7e7d748c2c5df2ffe2c07f52740158d931ebf9c1e9808f53813916' && resources['dom/nodes/Document-createElementNS.js'] === 'afe9bf9bc08be2a708b029c3b943375e6306a915616bfb97b9d79838f0ac9b80'); }

export const CASES = Object.freeze([]);

export const CREATE_HTML_DOCUMENT = 'dom/nodes/DOMImplementation-createHTMLDocument.html';
export function validCreateHtmlDocument(file, resources) { return file !== CREATE_HTML_DOCUMENT || (resources[file] === '4494f6f78f81e836eae1b8d7f7fee4fd77845a9d958a293aa33f5cb04ea7c16f' && resources['dom/nodes/DOMImplementation-createHTMLDocument.js'] === '380b8d707db8e3722374c1c5ae9094027c5df9cc60dcfc9d51a757ae9bf70f88'); }
