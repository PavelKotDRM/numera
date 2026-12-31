"""Check the commands used in CI without invoking a cross-platform linker."""
from unittest import TestCase
from unittest.mock import patch

import ci_build


class NativeBuild(TestCase):
    def test_only_the_apple_test_harness_is_serial(self):
        for host in ci_build.PLATFORMS:
            with self.subTest(host=host), patch.object(ci_build, "HOST", host), \
                    patch.object(ci_build, "run") as run, \
                    patch("sys.argv", ["ci_build.py", "--offline"]):
                ci_build.main()
                tests = [call for call in run.call_args_list if call.args[:2] == ("cargo", "test")]
                self.assertEqual(len(tests), 1)
                expected = ["cargo", "test", "--release", "--locked", "--all-features"]
                if "windows" in host:
                    expected.extend(["--target", host])
                    self.assertIn("+crt-static",
                                  tests[0].kwargs["env"]["CARGO_TARGET_X86_64_PC_WINDOWS_MSVC_RUSTFLAGS"])
                expected.append("--offline")
                if host.endswith("-apple-darwin"):
                    expected.extend(["--", "--test-threads=1"])
                self.assertEqual(tests[0].args, tuple(expected))
                for call in run.call_args_list[1:]:
                    self.assertNotIn("--test-threads=1", call.args)
