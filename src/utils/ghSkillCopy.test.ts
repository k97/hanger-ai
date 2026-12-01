import { describe, it, expect } from "vitest";
import { ghFailureLine } from "./ghSkillCopy";
import { pluginFailureLine } from "./pluginCopy";

describe("ambiguous_name", () => {
  it("gh_update_with_two_skills_of_one_name_says_so_and_names_the_skill", () => {
    // `gh_skill::update` refuses before it runs gh when two store folders answer to one listed name.
    expect(ghFailureLine("ambiguous_name", "pdf-tools")).toBe(
      "More than one skill in the global store goes by pdf-tools, so Hanger didn't update any of them. Give one of them another name and try again."
    );
  });

  it("is_not_the_cli_refused_line_it_fell_back_to", () => {
    expect(ghFailureLine("ambiguous_name", "x")).not.toBe(ghFailureLine("cli_refused", "x"));
  });

  it("a_plugin_never_gets_it_and_the_fallback_quotes_nothing", () => {
    expect(pluginFailureLine("ambiguous_name")).toBe(pluginFailureLine("cli_refused"));
  });
});
