import { Router } from "@solidjs/router";
import { render } from "solid-js/web";
import App from "./App";
import "./styles/index.css";

const container = document.querySelector("#root")!;

render(() => (
    <Router>
        <App/>
    </Router>
), container);
