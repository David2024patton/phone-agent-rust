package net.itak.phoneagent;

import java.util.List;

/**
 * Standalone tests for ContentBoxes, the pure box
 * decisions of the content box family (0.36.139). No
 * Android runtime is needed: compile this file together
 * with ContentBoxes.java and run it.
 *
 *   javac -d /tmp/cbt ContentBoxes.java ContentBoxesTest.java
 *   java -cp /tmp/cbt net.itak.phoneagent.ContentBoxesTest
 *
 * The shapes pinned: an html block is a site whatever
 * its tag says when the content plainly is a page; an
 * svg block is a diagram; mermaid is code until a
 * renderer ships; preview lines count and cut the way
 * the boxes show them; files classify by extension;
 * sheet previews honor quotes and caps.
 */
public final class ContentBoxesTest {

    private static int passed = 0;

    private static void check(String name, boolean cond) {
        if (!cond) {
            throw new AssertionError(name + " failed");
        }
        passed++;
        System.out.println("ok - " + name);
    }

    public static void main(String[] args) {
        // Block classification.
        check("html tag is a site",
            ContentBoxes.boxKindForBlock("html", "<p>x</p>")
                == ContentBoxes.BoxKind.SITE);
        check("untagged page content is a site",
            ContentBoxes.boxKindForBlock("",
                "<!DOCTYPE html>\n<html></html>")
                == ContentBoxes.BoxKind.SITE);
        check("svg tag is a diagram",
            ContentBoxes.boxKindForBlock("svg", "<svg/>")
                == ContentBoxes.BoxKind.DIAGRAM);
        check("svg content is a diagram",
            ContentBoxes.boxKindForBlock("xml",
                "<?xml version=\"1.0\"?>\n<svg></svg>")
                == ContentBoxes.BoxKind.DIAGRAM);
        check("mermaid is code until a renderer ships",
            ContentBoxes.boxKindForBlock("mermaid",
                "graph TD\n A-->B")
                == ContentBoxes.BoxKind.CODE);
        check("plain code is code",
            ContentBoxes.boxKindForBlock("rust", "fn main() {}")
                == ContentBoxes.BoxKind.CODE);

        // Line facts.
        check("line count ignores one trailing newline",
            ContentBoxes.lineCount("a\nb\nc\n") == 3);
        check("line count of empty is zero",
            ContentBoxes.lineCount("") == 0);
        check("first lines cut at the cap",
            "a\nb".equals(
                ContentBoxes.firstLines("a\nb\nc\nd", 2)));
        check("first lines keep short code whole",
            "a\nb".equals(ContentBoxes.firstLines("a\nb", 8)));
        check("has more lines past the cap",
            ContentBoxes.hasMoreLines("a\nb\nc", 2)
                && !ContentBoxes.hasMoreLines("a\nb", 2));

        // File classification.
        check("pdf file is a pdf box",
            ContentBoxes.fileKindFor("Report.PDF")
                == ContentBoxes.BoxKind.PDF);
        check("csv file is a sheet box",
            ContentBoxes.fileKindFor("a/b/data.csv")
                == ContentBoxes.BoxKind.SHEET);
        check("tsv file is a sheet box",
            ContentBoxes.fileKindFor("data.tsv")
                == ContentBoxes.BoxKind.SHEET);
        check("png file is a picture box",
            ContentBoxes.fileKindFor("shot.png")
                == ContentBoxes.BoxKind.PICTURE);
        check("svg file is a diagram box",
            ContentBoxes.fileKindFor("flow.svg")
                == ContentBoxes.BoxKind.DIAGRAM);
        check("zip file is a generic file box",
            ContentBoxes.fileKindFor("bundle.zip")
                == ContentBoxes.BoxKind.FILE);
        check("known target by extension",
            ContentBoxes.isKnownFileTarget("x/y.pdf")
                && !ContentBoxes.isKnownFileTarget("x/y")
                && !ContentBoxes.isKnownFileTarget("x/y.exe"));
        check("base name strips the path",
            "results.csv".equals(
                ContentBoxes.baseName("workspace/out/results.csv")));

        // Sheet preview.
        List<List<String>> rows = ContentBoxes.sheetPreview(
            "name,age\nAda,36\nGrace,85\n", 6, 4, ',');
        check("sheet rows parse",
            rows.size() == 3 && "Ada".equals(rows.get(1).get(0))
                && "85".equals(rows.get(2).get(1)));
        rows = ContentBoxes.sheetPreview(
            "a,\"b,c\",d\n", 6, 4, ',');
        check("quoted comma stays in its cell",
            rows.size() == 1 && rows.get(0).size() == 3
                && "b,c".equals(rows.get(0).get(1)));
        rows = ContentBoxes.sheetPreview(
            "a,\"say \"\"hi\"\"\"\n", 6, 4, ',');
        check("doubled quote reads as one",
            rows.size() == 1
                && "say \"hi\"".equals(rows.get(0).get(1)));
        rows = ContentBoxes.sheetPreview(
            "1,2,3\n4,5,6\n7,8,9\n", 2, 2, ',');
        check("row and column caps hold",
            rows.size() == 2 && rows.get(0).size() == 2
                && rows.get(1).size() == 2);
        check("tab delimiter for tsv names",
            ContentBoxes.delimiterFor("x.tsv", "a\tb") == '\t'
                && ContentBoxes.delimiterFor("x.csv", "a,b")
                    == ',');

        // Renderable body (0.36.141): the cut-off page
        // class. The pinned shapes are the battery pages
        // of the 0.36.141 reproduction, including the
        // actual stored page that showed blank.
        check("a full page has a renderable body",
            ContentBoxes.hasRenderableBody(
                "<!DOCTYPE html>\n<html><head><title>T</title>"
                + "</head><body><h1>Hi</h1></body></html>"));
        check("a script-built page counts: its body tag exists",
            ContentBoxes.hasRenderableBody(
                "<html><head><title>T</title></head><body>"
                + "<div id=\"app\"></div><script>"
                + "document.getElementById('app').textContent = 'x';"
                + "</script></body></html>"));
        check("a cut-off page has no renderable body",
            !ContentBoxes.hasRenderableBody(
                "<!DOCTYPE html>\n<html lang=\"en\">\n<head>\n"
                + "<meta charset=\"utf-8\">\n"
                + "<title>Training Set Builder</title>\n<style>\n"
                + "  @page { size: Letter; margin: 0.7in; }\n"
                + "  body { font-family: Georgia, serif; }\n"
                + "  ul { padding-left: 1.3em; }"));
        check("an unclosed script in the head swallows the page",
            !ContentBoxes.hasRenderableBody(
                "<html><head><script>var x = 1;"));
        check("a bare fragment renders",
            ContentBoxes.hasRenderableBody("<p>hello</p>"));
        check("text after a closed head is body content",
            ContentBoxes.hasRenderableBody(
                "<html><head><title>T</title></head>"
                + "loose text"));
        check("nothing after a closed head is not a page",
            !ContentBoxes.hasRenderableBody(
                "<html><head><title>T</title></head>  \n "));
        check("a finished empty body still counts",
            ContentBoxes.hasRenderableBody(
                "<html><head></head><body></body></html>"));
        check("a head-only document with closed style shows nothing",
            !ContentBoxes.hasRenderableBody(
                "<html><head><style>p { color: red; }</style>"));
        check("text before an unclosed style still renders",
            ContentBoxes.hasRenderableBody(
                "<html><head>hello<style>p {"));
        check("empty and null pages have no body",
            !ContentBoxes.hasRenderableBody("")
                && !ContentBoxes.hasRenderableBody(null)
                && !ContentBoxes.hasRenderableBody("  \n "));
        check("a bodytext tag is not a body",
            !ContentBoxes.hasRenderableBody(
                "<html><head><bodytext>"));

        System.out.println("ContentBoxesTest: " + passed
            + " checks passed");
    }
}
