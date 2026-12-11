import { afterEach } from "vitest";

import { guardDoubleClicks } from "./clicks";

guardDoubleClicks(document);

afterEach(() => localStorage.clear());
