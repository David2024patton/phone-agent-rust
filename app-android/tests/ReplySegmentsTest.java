package net.itak.phoneagent;

import java.util.List;

/**
 * Standalone tests for ReplySegments, the pure reply
 * splitter (0.36.139 shapes included). No Android
 * runtime is needed: compile this file together with
 * ReplySegments.java and ContentBoxes.java and run it.
 *
 *   javac -d /tmp/rst ReplySegments.java ContentBoxes.java \
 *       ReplySegmentsTest.java
 *   java -cp /tmp/rst net.itak.phoneagent.ReplySegmentsTest
 *
 * The shapes pinned: a closed fence is a block; an
 * unclosed fence is a block carrying what it has (never
 * a whole-reply plain fallback), flagged open only in a
 * streaming parse; a markdown file link and a bare file
 * path become FILE_REF candidates; web links, mentions,
 * and ordinary prose stay text; inline code and bold
 * keep working around all of it.
 */
public final class ReplySegmentsTest {

    private static int passed = 0;

    private static void check(String name, boolean cond) {
        if (!cond) {
            throw new AssertionError(name + " failed");
        }
        passed++;
        System.out.println("ok - " + name);
    }

    private static ReplySegments.Segment only(
            List<ReplySegments.Segment> segs,
            ReplySegments.Kind kind) {
        ReplySegments.Segment found = null;
        for (ReplySegments.Segment s : segs) {
            if (s.kind == kind) {
                if (found != null) return null;
                found = s;
            }
        }
        return found;
    }

    public static void main(String[] args) {
        // Plain text stays one text segment.
        List<ReplySegments.Segment> segs =
            ReplySegments.parse("just words");
        check("plain text is one text segment",
            segs.size() == 1
                && segs.get(0).kind == ReplySegments.Kind.TEXT);

        // A closed fence is a code block with its language.
        segs = ReplySegments.parse(
            "before\n```java\nint x = 1;\n```\nafter");
        ReplySegments.Segment block =
            only(segs, ReplySegments.Kind.CODE_BLOCK);
        check("closed fence is a block",
            block != null && "java".equals(block.language)
                && "int x = 1;".equals(block.text)
                && !block.open);

        // An unclosed fence in a finished parse is still
        // a block carrying what it has, not plain text.
        segs = ReplySegments.parse(
            "here is the page\n```html\n<html>\n<body>hi");
        block = only(segs, ReplySegments.Kind.CODE_BLOCK);
        check("unclosed fence finishes as a block",
            block != null && !block.open
                && block.text.contains("<body>hi")
                && segs.get(0).kind == ReplySegments.Kind.TEXT);

        // The same text mid-stream flags the block open.
        segs = ReplySegments.parseStreaming(
            "here is the page\n```html\n<html>\n<body>hi");
        block = only(segs, ReplySegments.Kind.CODE_BLOCK);
        check("unclosed fence streams as an open block",
            block != null && block.open);

        // A fence still empty mid-stream is an open,
        // empty block, never raw fence text.
        segs = ReplySegments.parseStreaming("look\n```py\n");
        block = only(segs, ReplySegments.Kind.CODE_BLOCK);
        check("just-opened fence is an open block",
            block != null && block.open && block.text.isEmpty());

        // A markdown link to a file is a reference with
        // its label and target.
        segs = ReplySegments.parse(
            "Done. [The report](report.pdf) is ready.");
        ReplySegments.Segment ref =
            only(segs, ReplySegments.Kind.FILE_REF);
        check("markdown file link is a reference",
            ref != null && "report.pdf".equals(ref.refTarget)
                && "The report".equals(ref.refLabel)
                && "[The report](report.pdf)".equals(ref.text));

        // An image embed to a workspace path is a
        // reference too.
        segs = ReplySegments.parse(
            "![chart](workspace/chart.png)");
        ref = only(segs, ReplySegments.Kind.FILE_REF);
        check("image embed is a reference",
            ref != null && "workspace/chart.png".equals(ref.refTarget)
                && "chart".equals(ref.refLabel));

        // A web link is not a file reference, even when
        // it ends in a file extension.
        segs = ReplySegments.parse(
            "See [the doc](https://example.com/a.pdf) now.");
        check("web link stays text",
            only(segs, ReplySegments.Kind.FILE_REF) == null);

        // A bare path in prose is a reference; the
        // sentence period after it is not part of it.
        segs = ReplySegments.parse(
            "I saved it to workspace/out/results.csv.");
        ref = only(segs, ReplySegments.Kind.FILE_REF);
        check("bare path is a reference",
            ref != null
                && "workspace/out/results.csv".equals(ref.refTarget)
                && "results.csv".equals(ref.refLabel));

        // A bare file name alone is a reference.
        segs = ReplySegments.parse("Open summary.pdf to see it.");
        ref = only(segs, ReplySegments.Kind.FILE_REF);
        check("bare file name is a reference",
            ref != null && "summary.pdf".equals(ref.refTarget));

        // An email address is never a reference.
        segs = ReplySegments.parse("Mail bob@files.pdf today.");
        check("email stays text",
            only(segs, ReplySegments.Kind.FILE_REF) == null);

        // A mention is never a reference.
        segs = ReplySegments.parse("@Coder see plan.md please.");
        check("mention-shaped token is left alone",
            only(segs, ReplySegments.Kind.FILE_REF) == null
                || !"@Coder".equals(
                    only(segs, ReplySegments.Kind.FILE_REF).refTarget));

        // A file name inside a code block is block text,
        // not a reference.
        segs = ReplySegments.parse("```\nreport.pdf\n```");
        check("file name in a block stays block text",
            only(segs, ReplySegments.Kind.FILE_REF) == null
                && only(segs, ReplySegments.Kind.CODE_BLOCK) != null);

        // A file name inside inline code stays inline.
        segs = ReplySegments.parse("Run `make report.pdf` now.");
        check("file name in inline code stays inline",
            only(segs, ReplySegments.Kind.FILE_REF) == null
                && only(segs, ReplySegments.Kind.INLINE_CODE) != null);

        // Inline code and bold still split as before.
        segs = ReplySegments.parse("a `x` and **b** end");
        check("inline code still splits",
            only(segs, ReplySegments.Kind.INLINE_CODE) != null);
        check("bold still splits",
            only(segs, ReplySegments.Kind.BOLD) != null);

        // hasCode sees blocks and references alike.
        check("hasCode sees a reference",
            ReplySegments.hasCode(
                ReplySegments.parse("see data.csv")));
        check("hasCode is false for plain words",
            !ReplySegments.hasCode(
                ReplySegments.parse("nothing here")));

        System.out.println("ReplySegmentsTest: " + passed
            + " checks passed");
    }
}
