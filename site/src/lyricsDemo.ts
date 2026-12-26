/** Lines that light up word by word, as in Now Playing. Runs only while it is on screen. */
const LINE_SEC = 4;
/** Part of a line's time that is sung; the rest is breath. */
const SUNG = 0.8;

export function startLyrics(section: HTMLElement) {
  const lines = [...section.querySelectorAll<HTMLElement>("#lines p")];
  const button = section.querySelector<HTMLButtonElement>("#play")!;
  const clock = section.querySelector("#at")!;
  const total = lines.length * LINE_SEC;
  let at = 1.6;
  let playing = !matchMedia("(prefers-reduced-motion: reduce)").matches;
  let seen = false;
  let last = 0;
  let frame = 0;

  function draw() {
    const now = Math.floor(at / LINE_SEC);
    lines.forEach((line, i) => {
      line.dataset.now = String(i === now);
      const words = line.children;
      const sung = i === now ? Math.ceil(((at % LINE_SEC) / LINE_SEC / SUNG) * words.length) : i < now ? words.length : 0;
      for (let w = 0; w < words.length; w++) words[w].classList.toggle("sung", w < sung);
    });
    section.style.setProperty("--at", `${(at / total) * 100}%`);
    clock.textContent = `0:${String(Math.floor(at)).padStart(2, "0")}`;
  }

  function tick(time: number) {
    // A frame that comes late, after the page slept, does not skip lines.
    at = (at + Math.min((time - last) / 1000, 0.1)) % total;
    last = time;
    draw();
    frame = requestAnimationFrame(tick);
  }

  function update() {
    button.setAttribute("aria-label", playing ? "Dừng phần chạy lời" : "Phát phần chạy lời");
    section.dataset.playing = String(playing && seen);
    cancelAnimationFrame(frame);
    if (!playing || !seen) return;
    last = performance.now();
    frame = requestAnimationFrame(tick);
  }

  button.addEventListener("click", () => {
    playing = !playing;
    update();
  });
  new IntersectionObserver(([entry]) => {
    seen = entry.isIntersecting;
    update();
  }).observe(section);
  draw();
  update();
}
