import { describe, expect, it } from "vitest";
import { indexMarkdownForPreview } from "./markdownPreviewTokenizer";

const source = `# Week 12 Efficacy Snapshot

这是一段普通 Markdown 正文。Fabric 负责编辑 source，Clarion 负责审阅 artifact 和 diagnostics。

\`\`\`{tableout #tbl-week12}
contrast CHG by TRT01A
  pattern change_from_baseline_contrast
  use ADEFF
end
\`\`\`

hello proofic！

\`\`\`{figureout #fig-profile}
figure CHG by AVISIT
  pattern longitudinal_profile
  use ADEFF
end
\`\`\`
`;

describe("indexMarkdownForPreview", () => {
  it("treats headings as sections instead of duplicated text artifacts", () => {
    const index = indexMarkdownForPreview(source);

    expect(index.sections.map((section) => section.heading)).toEqual([
      "Opening",
      "Week 12 Efficacy Snapshot",
    ]);
    expect(texts(index)).not.toContain("Week 12 Efficacy Snapshot");
  });

  it("keeps paragraphs outside executable fences in source order", () => {
    const index = indexMarkdownForPreview(source);

    expect(texts(index)).toEqual([
      "这是一段普通 Markdown 正文。Fabric 负责编辑 source，Clarion 负责审阅 artifact 和 diagnostics。",
      "hello proofic！",
    ]);
  });

  it("does not leak executable fenced block content into text artifacts", () => {
    const index = indexMarkdownForPreview(source);
    const joined = texts(index).join("\n");

    expect(joined).not.toContain("```{tableout");
    expect(joined).not.toContain("```{figureout");
    expect(joined).not.toContain("contrast CHG");
    expect(joined).not.toContain("figure CHG");
  });

  it("maps executable fenced block spans by explicit block id", () => {
    const index = indexMarkdownForPreview(source);

    expect(index.executableSpanByBlockId.has("tbl-week12")).toBe(true);
    expect(index.executableSpanByBlockId.has("fig-profile")).toBe(true);
    expect(index.executableSpanByBlockId.get("tbl-week12")?.start).toBeLessThan(
      index.executableSpanByBlockId.get("fig-profile")?.start ?? 0,
    );
  });

  it("keeps pre-heading paragraphs under the opening section", () => {
    const index = indexMarkdownForPreview(`Intro paragraph before title.\n\n# Title\n\nBody.`);

    expect(index.sections[0]).toMatchObject({
      heading: "Opening",
      level: 0,
      source_span: null,
    });
    expect(texts(index)).toEqual(["Intro paragraph before title.", "Body."]);
  });

  it("assigns stable hierarchical section ordinals", () => {
    const index = indexMarkdownForPreview(`# A\n\n## B\n\n## C\n\n# D\n\n### E`);

    expect(index.sections.map((section) => section.ordinal)).toEqual([
      null,
      "1",
      "1.1",
      "1.2",
      "2",
      "2.1.1",
    ]);
  });
});

function texts(index: ReturnType<typeof indexMarkdownForPreview>) {
  return index.textArtifacts.flatMap((artifact) =>
    artifact.blocks.map((block) => block.text),
  );
}
