import React from "react";
import ReactDOM from "react-dom/client";
import App from "./App";
import SpatialHudApp from "./windows/SpatialHudApp";
import "./styles.css";

function resolveWindowKind(): "hud" | "dock" {
  if (typeof window !== "undefined") {
    const params = new URLSearchParams(window.location.search);
    if (params.get("window") === "hud") {
      return "hud";
    }
  }
  return "dock";
}

const RootComponent = resolveWindowKind() === "hud" ? SpatialHudApp : App;

ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
  <React.StrictMode>
    <RootComponent />
  </React.StrictMode>,
);
