import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import "./App.css";

function App() {
  const [status, setStatus] = useState("Connecting to the core...");

  useEffect(() => {
    invoke<string>("core_version")
      .then((version) => setStatus(`Core version ${version}`))
      .catch((error) => setStatus(`Could not reach the core: ${error}`));
  }, []);

  return (
    <main>
      <h1>MakeShyft</h1>
      <p>{status}</p>
    </main>
  );
}

export default App;
