"""_shared.transcript_rows: a long session is read once, and the cache never serves stale rows."""
import json
import pathlib

import support
from _shared import state_dir, transcript_rows


class TranscriptCacheTest(support.RepoCase):
    def append(self, *rows):
        with open(self.transcript.path, "a", encoding="utf-8") as fh:
            fh.writelines(json.dumps(row) + "\n" for row in rows)

    def texts(self):
        return [b.get("text") for row in transcript_rows(str(self.transcript.path))
                for b in row["message"]["content"] if isinstance(b, dict)]

    def test_transcript_rows_appended_after_a_read_are_returned(self):
        self.transcript.say("first").save()
        self.assertEqual(self.texts(), ["first"])
        self.append({"type": "assistant", "message": {"content": [{"type": "text",
                                                                    "text": "second"}]}})
        self.assertEqual(self.texts(), ["first", "second"])

    def test_transcript_rows_rewritten_file_drops_the_old_rows(self):
        self.transcript.say("old").save()
        self.assertEqual(self.texts(), ["old"])
        support.Transcript(self.transcript.path).say("new").say("and more").save()
        self.assertEqual(self.texts(), ["new", "and more"])

    def test_transcript_rows_half_written_line_is_read_once_finished(self):
        self.transcript.say("first").save()
        line = json.dumps({"type": "assistant",
                           "message": {"content": [{"type": "text", "text": "late"}]}})
        with open(self.transcript.path, "a", encoding="utf-8") as fh:
            fh.write(line[:20])
        self.assertEqual(self.texts(), ["first"])
        with open(self.transcript.path, "a", encoding="utf-8") as fh:
            fh.write(line[20:] + "\n")
        self.assertEqual(self.texts(), ["first", "late"])

    def test_transcript_rows_bookkeeping_rows_and_tool_output_are_left_out(self):
        self.transcript.call("Read", file_path="a.md")
        self.transcript.rows[-1]["message"]["content"][0]["content"] = "x" * 1000
        self.transcript.rows.append({"type": "api-request-blob",
                                     "message": {"content": [{"type": "tool_result",
                                                              "tool_use_id": "t1"}]}})
        self.transcript.save()
        rows = transcript_rows(str(self.transcript.path))
        self.assertEqual([row["type"] for row in rows], ["assistant", "user"])
        self.assertNotIn("content", rows[1]["message"]["content"][0])
        self.assertEqual(rows[0]["message"]["content"][0]["input"], {"file_path": "a.md"})

    def test_transcript_rows_cache_is_kept_in_the_hook_state_folder(self):
        self.transcript.say("first").save()
        transcript_rows(str(self.transcript.path))
        cached = list(pathlib.Path(state_dir(), "transcripts").glob("*.json"))
        self.assertEqual(len(cached), 1)
