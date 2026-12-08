import { render } from "solid-js/web";

import { App } from "./App";
import { guardDoubleClicks } from "./clicks";
import "./styles/tokens.css";
import "./styles/base.css";

guardDoubleClicks(document);
const root = document.getElementById("root");
if (root) render(() => <App />, root);
