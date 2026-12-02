import json
import os
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

import native_linux_158 as native
import native_linux_x64_bindgen_158 as x64


class X64Bindgen(unittest.TestCase):
    def test_explicit_tools_smoke_and_receipt(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp); llvm = root/'llvm'; prefix = root/'bindgen'
            tools = [llvm/'bin/clang', llvm/'lib/libclang.so', prefix/'bin/bindgen']
            for path in tools:
                path.parent.mkdir(parents=True, exist_ok=True)
                path.write_bytes(b'\x7fELF\x02\x01'+bytes(12)+b'\x3e\x00')
            resource = llvm/'resource'; resource.mkdir()
            env = dict(CLANG_PATH=str(tools[0]), LIBCLANG_PATH=str(llvm/'lib'), RUSTY_V8_BINDGEN_RESOURCE_DIR=str(resource))
            def output(*args):
                return 'bindgen 0.72.0' if str(args[0]).endswith('/bindgen') else 'Ubuntu clang version 21.1.8'
            with patch.dict(os.environ, env), patch.object(x64, 'output', side_effect=output), patch.object(x64, 'bindgen_headers', return_value=(resource, [], 'a'*64)) as smoke:
                receipt = root/'receipt.json'
                x64.configure(root/'source', prefix, llvm, receipt)
                self.assertEqual(smoke.call_args.kwargs, {'target': 'x86_64-unknown-linux-gnu'})
                record=json.loads(receipt.read_text())
                self.assertEqual(record['headerSmokeSha256'], 'a'*64)
                self.assertEqual(record['environment'], env)
                self.assertFalse(record['abiCeilingProven'])
                self.assertEqual(len(record['toolSha256']), 3)
            with patch.dict(os.environ, {}, clear=True), patch.object(x64, 'output') as run:
                with self.assertRaisesRegex(ValueError, 'explicit'):
                    x64.configure(root/'source', prefix, llvm, root/'missing.json')
                run.assert_not_called()
            with patch.dict(os.environ, env), patch.object(x64, 'output', return_value='Ubuntu clang version 14.0.0'):
                with self.assertRaisesRegex(ValueError, '21.1'):
                    x64.configure(root/'source', prefix, llvm, root/'old.json')
            tools[1].write_bytes(b'not native ELF')
            with patch.dict(os.environ, env):
                with self.assertRaisesRegex(ValueError, 'x64 ELF'):
                    x64.configure(root/'source', prefix, llvm, root/'bad.json')

    def test_header_smoke_uses_x64_not_arm64(self):
        with tempfile.TemporaryDirectory() as tmp:
            root=Path(tmp); resource=root/'resource'; (resource/'include').mkdir(parents=True)
            for name in ['stdint.h','stddef.h','limits.h']:(resource/'include'/name).write_text('// builtin')
            with patch.object(native, 'output', return_value=str(resource)), patch.object(native.subprocess, 'check_output', return_value='pub const TURBO_V8_POINTER_BYTES: u32 = 8;') as run:
                native.bindgen_headers(root/'source',root/'prefix',root/'llvm',target='x86_64-unknown-linux-gnu')
                self.assertIn('--target=x86_64-unknown-linux-gnu',run.call_args.args[0])
                self.assertNotIn('--target=aarch64-unknown-linux-gnu',run.call_args.args[0])


if __name__=='__main__':unittest.main()
