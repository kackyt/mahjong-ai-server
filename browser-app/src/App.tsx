import { HashRouter, Route, Routes } from "react-router-dom";
import { GamePage } from "./app/pages/GamePage";
import { TitlePage } from "./app/pages/TitlePage";

function App() {
  return (
    <HashRouter>
      <Routes>
        <Route path="/" element={<TitlePage />} />
        <Route path="/game" element={<GamePage />} />
      </Routes>
    </HashRouter>
  );
}

export default App;
