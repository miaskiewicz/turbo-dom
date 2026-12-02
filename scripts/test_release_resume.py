"""Offline negative controls for the one-release publication recovery gate."""
import copy
import importlib.util
import unittest
from pathlib import Path

SPEC = importlib.util.spec_from_file_location('resume', Path(__file__).with_name('verify-release-resume.py'))
resume = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(resume)


class ResumeTest(unittest.TestCase):
    def proof(self):
        names = resume.REQUIRED_CI | {'preflight (versions + guards)',
                                     'Attach napi .node prebuilts to the GitHub release'}
        jobs = [{'name': name, 'status': 'completed', 'conclusion': 'success'} for name in names]
        return [
            {'object': {'sha': resume.TAG_OBJECT, 'type': 'tag', 'url':
                        f'https://api.github.com/repos/{resume.REPOSITORY}/git/tags/{resume.TAG_OBJECT}'}},
            {'tag': 'v0.8.8', 'object': {'sha': resume.SOURCE, 'type': 'commit'}},
            {'id': resume.RUN, 'head_sha': resume.SOURCE, 'head_branch': 'v0.8.8',
             'event': 'push', 'status': 'completed', 'path': '.github/workflows/publish.yml'},
            {'total_count': len(jobs), 'jobs': jobs},
            {'total_count': 5, 'artifacts': [{'name': f'bindings-{i}', 'expired': False} for i in range(5)]},
        ]

    def test_exact_green_release(self):
        self.assertEqual(resume.verify(*self.proof())['source_sha'], resume.SOURCE)

    def test_retag_different_commit_or_run_is_rejected(self):
        for index, key in ((0, 'object'), (1, 'object'), (2, 'head_sha'), (2, 'event'), (2, 'id')):
            data = self.proof()
            if key == 'object':
                data[index][key]['sha'] = '0' * 40
            else:
                data[index][key] = 'wrong'
            with self.subTest(index=index, key=key), self.assertRaises(ValueError):
                resume.verify(*data)

    def test_no_missing_failing_or_skipped_required_ci(self):
        for mode in ('missing', 'failure', 'skipped', 'unfinished', 'duplicate', 'partial'):
            data = self.proof()
            if mode == 'missing':
                data[3]['jobs'].pop()
                data[3]['total_count'] -= 1
            elif mode == 'duplicate':
                data[3]['jobs'].append(copy.deepcopy(data[3]['jobs'][0]))
                data[3]['total_count'] += 1
            elif mode == 'partial':
                data[3]['total_count'] += 1
            elif mode == 'unfinished':
                data[3]['jobs'][0]['status'] = 'in_progress'
            else:
                data[3]['jobs'][0]['conclusion'] = mode
            with self.subTest(mode=mode), self.assertRaises(ValueError):
                resume.verify(*data)

    def test_unexpected_ci_and_missing_or_expired_artifacts_rejected(self):
        for mode in ('new_ci', 'missing', 'expired', 'partial'):
            data = self.proof()
            if mode == 'new_ci':
                data[3]['jobs'].append({'name': 'ci / unknown', 'conclusion': 'skipped'})
                data[3]['total_count'] += 1
            elif mode == 'missing':
                data[4]['artifacts'].pop()
                data[4]['total_count'] -= 1
            elif mode == 'expired':
                data[4]['artifacts'][0]['expired'] = True
            else:
                data[4]['total_count'] += 1
            with self.subTest(mode=mode), self.assertRaises(ValueError):
                resume.verify(*data)

    def test_only_known_partial_mode_jobs_may_be_skipped(self):
        data = self.proof()
        for name in resume.ALLOWED_SKIPS:
            data[3]['jobs'].append({'name': name, 'conclusion': 'skipped'})
            data[3]['total_count'] += 1
        resume.verify(*data)
