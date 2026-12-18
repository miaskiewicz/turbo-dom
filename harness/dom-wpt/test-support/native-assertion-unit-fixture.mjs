// Consumer mocks only. Never count this fixture as live native host evidence.
import {NATIVE_ASSERTION_CAPTURE_SHA256} from '../native-assertion-delivery.mjs';
import captured from '../fixtures/native-assertion-delivery-canonical.json' with {type:'json'};
import {requiresNativeAssertion} from '../native-assertion-scope.mjs';
import {prepareBatteryReport,checkedBatteryOutcome,summarizeBatteryReports} from '../battery-run.mjs';
import {compareBattery} from '../battery-compare.mjs';
import {failureOracle} from '../failure-oracle.mjs';
import {applyRuntimeReports} from '../uncovered-report.mjs';
import {auditPair} from '../adapter-validation.mjs';
import {specBatteryReport} from '../battery-spec-report.mjs';
export function nativeAssertionUnitReport(engine,row,file=row?.file) {if(row&&engine==='browserEnv'&&requiresNativeAssertion(file)&&!Object.hasOwn(row,'assertionHost'))row.assertionHost={...structuredClone(captured.receipt),captureSha256:NATIVE_ASSERTION_CAPTURE_SHA256};return row;}
export function nativeAssertionUnitBattery(battery) {if(battery)for(const row of battery.reports??[])nativeAssertionUnitReport(battery.engine,row);return battery;}
export function prepareNativeAssertionFixture(result,engine,row,...args){nativeAssertionUnitReport(engine,result,row.source);return prepareBatteryReport(result,engine,row,...args);}
export function checkedNativeAssertionFixture(result,engine,file){nativeAssertionUnitReport(engine,result,file);return checkedBatteryOutcome(result,engine,file);}
export function summarizeNativeAssertionFixture(variants,reports,engine){for(const row of reports)nativeAssertionUnitReport(engine,row);return summarizeBatteryReports(variants,reports,engine);}
export function compareNativeAssertionFixture(candidate,chrome,...args){return compareBattery(nativeAssertionUnitBattery(candidate),chrome,...args);}
export function oracleNativeAssertionFixture(candidate,chrome,...args){return failureOracle(nativeAssertionUnitBattery(candidate),chrome,...args);}
export function applyNativeAssertionFixture(report,rows,batteries,...args){for(const battery of Object.values(batteries))nativeAssertionUnitBattery(battery);return applyRuntimeReports(report,rows,batteries,...args);}
export function auditNativeAssertionFixture(candidate,chrome,...args){return auditPair(nativeAssertionUnitBattery(candidate),chrome,...args);}
export function specNativeAssertionFixture(candidate){return specBatteryReport(nativeAssertionUnitBattery(structuredClone(candidate)));}
