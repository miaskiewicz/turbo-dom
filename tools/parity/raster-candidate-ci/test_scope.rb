#!/usr/bin/env ruby
# Offline structure/command equivalence checks; no compiler or network invocation.
require 'yaml'
require 'json'
require 'minitest/autorun'
require 'open3'

class RasterCandidateScope < Minitest::Test
  ROOT = File.expand_path('../../..', __dir__)
  FLAG = "github.event_name == 'workflow_dispatch' && inputs.raster_candidate_only"
  SKIPPED = %w[build test wasm layout v8 msrv guards complexity-rust complexity-js].freeze

  def setup
    original, status = Open3.capture2('git', '-C', ROOT, 'show',
                                    '5de28083:.github/workflows/ci.yml')
    assert status.success?, 'the reviewed baseline must exist locally'
    @baseline = YAML.load(original)
    @workflow = YAML.load_file(File.join(ROOT, '.github/workflows/ci.yml'))
    @jobs = @workflow.fetch('jobs')
    @old_jobs = @baseline.fetch('jobs')
  end

  def triggers(workflow)
    workflow.fetch('on') { workflow.fetch(true) }
  end

  def test_only_explicit_manual_dispatch_can_activate_partial_scope
    input = triggers(@workflow).fetch('workflow_dispatch').fetch('inputs').fetch('raster_candidate_only')
    assert_equal 'boolean', input.fetch('type')
    assert_equal false, input.fetch('default')
    assert_match(/PARTIAL/, input.fetch('description'))
    assert_equal triggers(@baseline).fetch('workflow_call'), triggers(@workflow).fetch('workflow_call')
    assert_nil triggers(@workflow).fetch('pull_request')
    assert_match(/#{Regexp.escape(FLAG)}.*PARTIAL.*not full CI/, @workflow.fetch('run-name'))
    assert_equal @old_jobs.keys, @jobs.keys
    SKIPPED.each do |job|
      assert_equal "${{ !(#{FLAG}) }}", @jobs.fetch(job).fetch('if')
      actual = @jobs.fetch(job).reject { |key, _| key == 'if' }
      assert_equal @old_jobs.fetch(job), actual, "ordinary #{job} job changed"
    end
  end

  def coverage_rows
    expression = @jobs.fetch('coverage').fetch('strategy').fetch('matrix').fetch('include')
    match = /\A\$\{\{ fromJSON\(#{Regexp.escape(FLAG)} && '(\[.*\])' \|\| '(\[.*\])'\) \}\}\z/.match(expression)
    refute_nil match, 'matrix must use the same explicit manual-only condition'
    [JSON.parse(match[1]), JSON.parse(match[2])]
  end

  def test_complete_original_matrix_and_unchanged_three_partial_rows
    partial, full = coverage_rows
    original = @old_jobs.fetch('coverage').fetch('strategy').fetch('matrix').fetch('include')
    assert_equal original, full
    assert_equal full.select { |row| row.fetch('crate') == 'turbo-dom-raster' }, partial
    assert_equal 3, partial.length
    partial.each { |row| assert_equal 100, row.fetch('floor') }
    assert_equal [600, 2400, 600], partial.map { |row| row.fetch('timeout', 600) }
    assert_equal @baseline.fetch('env'), @workflow.fetch('env')
    assert_equal '1.98.0', @workflow.fetch('env').fetch('RUST_TOOLCHAIN')
  end

  def test_full_coverage_commands_and_all_other_steps_unchanged
    old = @old_jobs.fetch('coverage')
    current = Marshal.load(Marshal.dump(@jobs.fetch('coverage')))
    current['name'] = old.fetch('name')
    current['strategy']['matrix']['include'] = old.fetch('strategy').fetch('matrix').fetch('include')
    current['steps'].reject! { |step| step.fetch('name', '').start_with?('PARTIAL tarpaulin', 'Record PARTIAL') }
    gate = current.fetch('steps').find { |step| step.fetch('name', '').start_with?('tarpaulin ') }
    assert_equal "${{ !(#{FLAG}) }}", gate.delete('if')
    assert_equal old, current
    partial = @jobs.fetch('coverage').fetch('steps').find { |step| step.fetch('name', '').start_with?('PARTIAL tarpaulin') }
    assert_equal "${{ #{FLAG} }}", partial.fetch('if')
    assert_equal 'bash', partial.fetch('shell'), 'tee must preserve failure with pipefail'
    assert_equal({ 'CARGO_BUILD_JOBS' => '1', 'RUST_TEST_THREADS' => '1' }, partial.fetch('env'))
    command = partial.fetch('run').strip
    assert_match(/ --locked --jobs 1 /, command)
    assert_match(/ -- --test-threads=1 2>&1 \| tee coverage\//, command)
    normalized = command.sub(' --locked --jobs 1', '').sub(/ -- --test-threads=1 2>&1 \| tee .*\z/, '')
    assert_equal gate.fetch('run').strip, normalized
    tool = @jobs.fetch('coverage').fetch('steps').find { |step| step['uses'] == 'taiki-e/install-action@v2' }
    assert_equal 'cargo-tarpaulin@0.37.5', tool.fetch('with').fetch('tool')
    upload = @jobs.fetch('coverage').fetch('steps').last
    assert_equal 'always()', upload.fetch('if')
    assert_equal old.fetch('steps').last, upload
  end

  def test_raster_tests_are_original_and_receipts_are_explicitly_partial
    old = @old_jobs.fetch('raster')
    current = Marshal.load(Marshal.dump(@jobs.fetch('raster')))
    current['name'] = old.fetch('name')
    marker = current.fetch('steps').find { |step| step.fetch('name', '').start_with?('Mark PARTIAL') }
    assert_equal "${{ #{FLAG} }}", marker.fetch('if')
    assert_match(/not full CI acceptance/, marker.fetch('run'))
    assert_match(/cargo metadata --locked/, marker.fetch('run'))
    current['steps'].delete(marker)
    assert_equal old, current
    receipt = @jobs.fetch('coverage').fetch('steps').find { |step| step.fetch('name', '').start_with?('Record PARTIAL') }
    assert_equal "${{ #{FLAG} }}", receipt.fetch('if')
    assert_equal '${{ github.sha }}', receipt.fetch('env').fetch('EXPECTED_SOURCE_SHA')
    assert_match(%r{coverage/.*candidate-source.json}, receipt.fetch('run'))
  end
end
