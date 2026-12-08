import { afterEach, describe, expect, it } from "vitest";

import { passFocus } from "./focus";

afterEach(() => {
  document.body.innerHTML = "";
});

const ROWS = `<main><h1 tabindex="-1">Memories</h1><div id="list"><div id="first"><button>Discard</button></div><div id="second"><button>Discard</button></div><div id="third"><button>Discard</button></div></div><input id="search"></main>`;

const byId = (id: string) => {
  const found = document.getElementById(id);
  if (!found) throw new Error(`Nothing has the id ${id}`);
  return found;
};

const discardIn = (id: string) => {
  const button = byId(id).querySelector("button");
  if (!button) throw new Error(`No Discard in the row ${id}`);
  return button;
};

describe("passFocus", () => {
  it("pass_focus_leaves_focus_where_the_user_moved_it_while_the_action_ran", () => {
    document.body.innerHTML = ROWS;
    discardIn("first").focus();
    const pass = passFocus();
    byId("search").focus();
    byId("first").remove();
    pass();
    expect(document.activeElement).toBe(byId("search"));
  });

  it("pass_focus_with_a_row_arriving_above_during_the_action_moves_to_the_row_after_the_removed_one", () => {
    document.body.innerHTML = ROWS;
    discardIn("second").focus();
    const pass = passFocus();
    byId("list").insertAdjacentHTML(
      "afterbegin",
      `<div id="newest"><button>Discard</button></div>`,
    );
    byId("second").remove();
    pass();
    expect(document.activeElement).toBe(discardIn("third"));
  });
});
