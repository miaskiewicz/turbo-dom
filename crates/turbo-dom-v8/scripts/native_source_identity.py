"""Checks that a pinned source checkout matches the files a build can read."""
import subprocess


def require_clean_checkout(directory, label):
    """Reject staged, unstaged, untracked and ignored files in a source tree."""
    for args, reason in (
        (("diff", "--quiet", "--ignore-submodules=none"), "unstaged changes"),
        (("diff", "--cached", "--quiet", "--ignore-submodules=none"), "staged changes"),
    ):
        result = subprocess.run(["git", "-C", str(directory), *args], check=False)
        if result.returncode == 1:
            raise ValueError(f"{label} source has {reason}")
        if result.returncode:
            raise subprocess.CalledProcessError(result.returncode, result.args)
    # Do not apply ignore rules: an ignored source/header can still be read by GN.
    untracked = subprocess.check_output(
        ["git", "-C", str(directory), "ls-files", "--others", "-z"]
    )
    if untracked:
        raise ValueError(f"{label} source has untracked or ignored files")
