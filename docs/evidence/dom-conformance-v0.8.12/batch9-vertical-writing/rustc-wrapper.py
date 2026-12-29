#!/usr/bin/env python3
import os,sys
compiler,*args=sys.argv[1:]
if '--crate-name' in args and args[args.index('--crate-name')+1]=='turbo_dom_layout' and '--test' in args:
    args += ['-C','instrument-coverage','-Z','coverage-options=branch']
os.execvp(compiler,[compiler,*args])
