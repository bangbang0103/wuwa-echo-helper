import React from "react";
import ReactDOM from "react-dom/client";
import "./styles/theme.css";
import { DashboardApp } from "./windows/DashboardApp";
import { HudApp } from "./windows/HudApp";
import { OrbApp } from "./windows/OrbApp";

const params = new URLSearchParams(window.location.search);
const winType = params.get("window") ?? "dashboard";

if (winType === "hud" || winType === "orb") {
  document.documentElement.classList.add("transparent-window");
  document.body.classList.add("transparent-window");
}

function Root() {
  if (winType === "hud") return <HudApp />;
  if (winType === "orb") return <OrbApp />;
  return <DashboardApp />;
}

ReactDOM.createRoot(document.getElementById("root")!).render(
  <React.StrictMode>
    <Root />
  </React.StrictMode>
);
