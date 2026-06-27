import { Route } from "@solidjs/router";
import { type Component } from "solid-js";
import Container from "./Container";

export const App: Component = () => {
    return (
        <>
            <Route path="/" component={Container}/>
        </>
    );
};

export default App;
