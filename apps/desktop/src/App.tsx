import { useState } from "react";
import { screens } from "./screens/registry";

export function App() {
  const [activeId, setActiveId] = useState(screens[0].id);
  const active = screens.find((screen) => screen.id === activeId) ?? screens[0];
  const ActiveScreen = active.component;

  return (
    <div className="app-shell">
      <nav className="sidebar" aria-label="주 메뉴">
        <div className="brand" aria-label="Aspido">
          <span className="brand-mark" aria-hidden="true">A</span>
          <span>Aspido</span>
        </div>
        <ul className="nav-list">
          {screens.map((screen) => (
            <li key={screen.id}>
              <button
                className={screen.id === active.id ? "nav-item active" : "nav-item"}
                type="button"
                aria-current={screen.id === active.id ? "page" : undefined}
                onClick={() => setActiveId(screen.id)}
              >
                <span className="nav-glyph" aria-hidden="true">◉</span>
                <span className="nav-label">{screen.label}</span>
              </button>
            </li>
          ))}
        </ul>
      </nav>
      <main className="workspace">
        <ActiveScreen />
      </main>
    </div>
  );
}
