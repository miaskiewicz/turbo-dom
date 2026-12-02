const {resolve}=require('node:path');
module.exports={rootDir:resolve(__dirname,'../../..'),testMatch:['<rootDir>/tools/parity/review3-integration/adapter.test.cjs'],testEnvironment:'<rootDir>/src/environment/jest.cjs',testEnvironmentOptions:{url:'https://jest.test/start/'},modulePathIgnorePatterns:['<rootDir>/pkg','<rootDir>/pkg-css','<rootDir>/pkg-css-web','<rootDir>/pkg-web'],maxWorkers:1};
