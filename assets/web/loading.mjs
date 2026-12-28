// Shows on the loading screen of the page how far the download of the game is. Trunk calls this.
// The game removes the screen itself, once it can be seen: see `end_loading` in src/ui/intro.rs.

export default function loading() {
  const screen = document.getElementById("loading");
  const bar = screen.querySelector("[role=progressbar]");
  const label = screen.querySelector("p");
  return {
    onProgress({ current, total }) {
      const part = total > 0 ? Math.min(1, current / total) : 0;
      bar.style.setProperty("--part", part);
      bar.setAttribute("aria-valuenow", Math.round(100 * part));
      // Compiling the program and its shaders comes next, and there is no telling how far that is.
      if (part === 1) label.textContent = "Starting…";
    },
    onFailure(error) {
      console.error(error);
      screen.classList.add("failed");
      label.textContent = "The game could not be loaded. Reload the page to try again.";
    },
  };
}
