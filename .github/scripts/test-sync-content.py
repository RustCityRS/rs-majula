"""Exercise the sync against local Git history. No network or game build required."""

import json
import runpy
import shutil
import tempfile
import unittest
from contextlib import chdir
from pathlib import Path

sync = runpy.run_path(str(Path(__file__).with_name("sync-content.py")))
git = sync["git"]


class ContentSync(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.enterContext(chdir(temp.name))
        self.repo = Path("upstream")
        git(".", "init", "-q", "-b", "245.2", self.repo)
        git(self.repo, "config", "user.name", "Test")
        git(self.repo, "config", "user.email", "test@example.com")
        git(self.repo, "config", "core.autocrlf", "false")
        for folder in ("scripts", "pack", "maps", "models"):
            (self.repo / folder).mkdir()
        self.write("scripts/quest.rs2", "first\nsecond\nthird\n")
        self.write("pack/npc.pack", "1=gull\n2=rat\n")
        self.write("pack/model.pack", "5=old\n")
        self.write("models/old.ob2", "upstream")
        self.write("maps/m1_2.jm2", "==== MAP ====\n==== NPC ====\n0 1 2: 1\n")
        self.old = self.commit()
        self.root = Path("content/245.2")
        shutil.copytree(self.repo, self.root, ignore=shutil.ignore_patterns(".git"))
        (self.root / "models/old.ob2").write_bytes(b"recovered")
        (self.root / "maps/m1_2.jm2").write_bytes(b"==== MAP ====\n")
        (self.root / "maps/n1_2.jm2").write_bytes(b"0 1 2: gull\n")
        self.lock = Path("content.lock")
        self.lock.write_text(json.dumps({"245.2": self.old}))

    def write(self, path, data):
        (self.repo / path).write_bytes(data.encode())

    def commit(self):
        git(self.repo, "add", "-A")
        git(self.repo, "commit", "-qm", "content")
        commit, tree = git(self.repo, "show", "-s", "--format=%H %T", "HEAD").decode().split()
        return {"commit": commit, "tree": tree}

    def test_rewritten_base_in_fresh_clone(self):
        git(self.repo, "commit", "--amend", "-qm", "rewritten")
        self.write("scripts/quest.rs2", "updated\n")
        new = self.commit()
        git(".", "clone", "-q", "--bare", "--no-local", self.repo, "fresh")
        self.assertFalse(sync["sync"]("fresh"))
        self.assertEqual(json.loads(self.lock.read_bytes()), {"245.2": new})
        self.assertEqual((self.root / "scripts/quest.rs2").read_bytes(), b"updated\n")

    def test_rewritten_tip_only_updates_commit(self):
        git(self.repo, "commit", "--amend", "-qm", "rewritten")
        new = git(self.repo, "rev-parse", "HEAD").decode().strip()
        self.assertFalse(sync["sync"](self.repo))
        self.assertEqual(json.loads(self.lock.read_bytes()), {"245.2": {**self.old, "commit": new}})

    def test_tree_on_another_branch_cannot_recover_pin(self):
        git(self.repo, "branch", "other")
        self.write("scripts/quest.rs2", "different\n")
        git(self.repo, "commit", "--amend", "-qam", "rewritten")
        self.assertTrue(sync["sync"](self.repo))
        self.assertEqual(json.loads(self.lock.read_bytes()), {"245.2": self.old})
        self.assertEqual((self.root / "scripts/quest.rs2").read_bytes(), b"first\nsecond\nthird\n")

    def test_inconsistent_pin_holds_revision(self):
        self.write("scripts/quest.rs2", "updated\n")
        new = self.commit()
        bad = {"245.2": {"commit": self.old["commit"], "tree": new["tree"]}}
        self.lock.write_text(json.dumps(bad))
        self.assertTrue(sync["sync"](self.repo))
        self.assertEqual(json.loads(self.lock.read_bytes()), bad)
        self.assertEqual((self.root / "scripts/quest.rs2").read_bytes(), b"first\nsecond\nthird\n")

    def test_renames_and_new_spawns(self):
        self.write("pack/npc.pack", "1=seagull\n2=rat\n")
        self.write("pack/model.pack", "5=new\n")
        (self.repo / "models/old.ob2").rename(self.repo / "models/new.ob2")
        self.write("maps/m1_2.jm2", "==== MAP ====\n==== NPC ====\n0 1 2: 1\n0 2 3: 2\n")
        (self.root / "maps/n3_4.jm2").write_bytes(b"0 4 5: gull\n")
        self.write("scripts/quest.rs2", "first\nsecond\nupstream\n")
        (self.root / "scripts/quest.rs2").write_bytes(b"ours\nsecond\nthird\n")
        new = self.commit()
        self.assertFalse(sync["sync"](self.repo))
        self.assertEqual(json.loads(self.lock.read_bytes()), {"245.2": new})
        self.assertEqual((self.root / "models/new.ob2").read_bytes(), b"recovered")
        self.assertFalse((self.root / "models/old.ob2").exists())
        self.assertEqual((self.root / "maps/m1_2.jm2").read_bytes(), b"==== MAP ====\n")
        self.assertEqual((self.root / "maps/n1_2.jm2").read_bytes(), b"0 1 2: seagull\n0 2 3: rat\n")
        self.assertEqual((self.root / "maps/n3_4.jm2").read_bytes(), b"0 4 5: seagull\n")
        self.assertEqual((self.root / "scripts/quest.rs2").read_bytes(), b"ours\nsecond\nupstream\n")
        self.assertFalse(sync["sync"](self.repo))

    def test_one_conflict_does_not_block_other_revisions(self):
        git(self.repo, "branch", "289")
        shutil.copytree(self.root, "content/289")
        self.lock.write_text(json.dumps({"245.2": self.old, "289": self.old}))
        self.write("pack/npc.pack", "1=seagull\n2=rat\n")
        self.write("scripts/quest.rs2", "changed\n")
        (self.root / "scripts/quest.rs2").write_bytes(b"local\n")
        self.commit()
        git(self.repo, "switch", "-q", "289")
        self.write("scripts/other.rs2", "new\n")
        new = self.commit()
        self.assertTrue(sync["sync"](self.repo))
        self.assertEqual(json.loads(self.lock.read_bytes()), {"245.2": self.old, "289": new})
        self.assertEqual((self.root / "pack/npc.pack").read_bytes(), b"1=gull\n2=rat\n")
        self.assertEqual((self.root / "scripts/quest.rs2").read_bytes(), b"local\n")
        self.assertEqual(Path("content/289/scripts/other.rs2").read_bytes(), b"new\n")

    def test_changed_model_data_holds_whole_revision(self):
        self.write("models/old.ob2", "replacement")
        self.write("scripts/quest.rs2", "changed\n")
        self.commit()
        self.assertTrue(sync["sync"](self.repo))
        self.assertEqual(json.loads(self.lock.read_bytes()), {"245.2": self.old})
        self.assertEqual((self.root / "scripts/quest.rs2").read_bytes(), b"first\nsecond\nthird\n")
        self.assertEqual((self.root / "models/old.ob2").read_bytes(), b"recovered")


if __name__ == "__main__":
    unittest.main()
