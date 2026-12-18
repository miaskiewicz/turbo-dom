// Old consumer mocks only. New guard tests use the real API.
export * from '../battery-run.mjs';
export * from '../uncovered-report.mjs';
export * from '../battery-compare.mjs';
export {prepareNativeAssertionFixture as prepareBatteryReport,checkedNativeAssertionFixture as checkedBatteryOutcome,summarizeNativeAssertionFixture as summarizeBatteryReports,applyNativeAssertionFixture as applyRuntimeReports,compareNativeAssertionFixture as compareBattery} from './native-assertion-unit-fixture.mjs';
