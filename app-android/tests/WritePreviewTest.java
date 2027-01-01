package net.itak.phoneagent;

import net.itak.phoneagent.runui.WritePreview;

/**
 * Standalone tests for WritePreview, the live write card's
 * reading of a still-streaming tool call (0.36.144). No
 * Android runtime is needed: compile this file together
 * with WritePreview.java and run it.
 *
 *   javac -d /tmp/wpt \
 *       src/net/itak/phoneagent/runui/WritePreview.java \
 *       tests/WritePreviewTest.java
 *   java -cp /tmp/wpt net.itak.phoneagent.WritePreviewTest
 *
 * The shapes pinned: a partial Write shows its path once
 * the field closes and counts only completed lines; a
 * path still arriving reads as arriving; Edit previews
 * its new text; a patch names its file from its header;
 * a non-write tool gets no preview.
 */
public final class WritePreviewTest {

    private static int passed = 0;

    private static void check(String name, boolean cond, String text) {
        if (!cond) {
            throw new AssertionError(name + " failed on: " + text);
        }
        passed++;
        System.out.println("ok - " + name);
    }

    public static void main(String[] args) {
        check("Write is a write tool", WritePreview.isWriteTool("Write"),
            "");
        check("Read is not", !WritePreview.isWriteTool("Read"), "");
        check("a non-write tool gets no preview",
            WritePreview.parse("Read", "{}") == null, "");

        // A Write mid-stream: path closed, content open
        // with two completed lines and a partial third.
        WritePreview.Draft d = WritePreview.parse("Write",
            "{\"file_path\":\"notes/plan.md\",\"content\":\"one\\ntwo\\nthree");
        check("path read once closed", "notes/plan.md".equals(d.path),
            String.valueOf(d.path));
        check("only completed lines count", d.lines == 2,
            String.valueOf(d.lines));
        check("still writing", d.writing, "");
        check("path label is the path",
            "notes/plan.md".equals(d.pathLabel()), d.pathLabel());

        // The path field itself still arriving: no path,
        // and the label says so.
        d = WritePreview.parse("Write", "{\"file_path\":\"notes/pl");
        check("path not read while open", d.path == null,
            String.valueOf(d.path));
        check("arriving label", d.pathLabel().contains("arriving"),
            d.pathLabel());

        // A finished Write: not writing, all lines counted.
        d = WritePreview.parse("Write",
            "{\"file_path\":\"a.txt\",\"content\":\"x\\ny\\n\"}");
        check("finished write is not writing", !d.writing, "");
        check("finished lines", d.lines == 2, String.valueOf(d.lines));

        // The path alias works too.
        d = WritePreview.parse("Write",
            "{\"path\":\"b.txt\",\"content\":\"z\\n\"}");
        check("path alias read", "b.txt".equals(d.path),
            String.valueOf(d.path));

        // Escaped quotes inside content do not end the
        // string early.
        d = WritePreview.parse("Write",
            "{\"file_path\":\"c.txt\",\"content\":\"say \\\"hi\\\"\\nnext");
        check("escaped quotes survive", d.lines == 1 && d.writing,
            String.valueOf(d.lines));

        // Edit: the new_string is the content being written.
        d = WritePreview.parse("Edit",
            "{\"file_path\":\"e.txt\",\"old_string\":\"old\","
                + "\"new_string\":\"new one\\nnew two\\npar");
        check("edit path", "e.txt".equals(d.path), String.valueOf(d.path));
        check("edit lines from new text", d.lines == 2,
            String.valueOf(d.lines));

        // MultiEdit: the first edit's new_string, read at
        // the edits array's depth.
        d = WritePreview.parse("MultiEdit",
            "{\"file_path\":\"m.txt\",\"edits\":[{\"old_string\":\"a\","
                + "\"new_string\":\"b\\nc\\n\"}]}");
        check("multi edit path", "m.txt".equals(d.path),
            String.valueOf(d.path));
        check("multi edit lines", d.lines == 2, String.valueOf(d.lines));

        // ApplyPatch: the file comes from the patch header.
        d = WritePreview.parse("ApplyPatch",
            "{\"patch\":\"*** Update File: src/Main.java\\n@@ -1 +1 @@\\n-old\\n+new\\n\"}");
        check("patch path from header", "src/Main.java".equals(d.path),
            String.valueOf(d.path));
        check("patch lines counted", d.lines == 4,
            String.valueOf(d.lines));

        System.out.println("WritePreviewTest: " + passed + " checks passed");
    }
}
