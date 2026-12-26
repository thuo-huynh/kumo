import "./site.css";
import "./home.css";
import { wearTheme, wornTheme } from "./look";
import { startLyrics } from "./lyricsDemo";
import { findRelease } from "./release";

const shot = document.querySelector<HTMLImageElement>("#shot")!;
const calm = matchMedia("(prefers-reduced-motion: reduce)");
const pictureOf = (id: string) => ({ src: `/img/home-${id}.webp`, srcset: `/img/home-${id}-960.webp 960w, /img/home-${id}.webp 1920w` });

let wanted = wornTheme();

function wear(id: string) {
  wearTheme(id);
  Object.assign(shot, pictureOf(id));
}

/** The Theme spreads over the page from the swatch that was picked. */
async function spread(id: string, from: Element) {
  wanted = id;
  const picture = Object.assign(new Image(), { sizes: shot.sizes }, pictureOf(id));
  await picture.decode().catch(() => {});
  if (wanted !== id) return;
  if (calm.matches || !document.startViewTransition) return wear(id);
  const box = from.getBoundingClientRect();
  const [x, y] = [box.x + box.width / 2, box.y + box.height / 2];
  const reach = Math.hypot(Math.max(x, innerWidth - x), Math.max(y, innerHeight - y));
  const change = document.startViewTransition(() => wear(id));
  await change.ready.then(
    () =>
      document.documentElement.animate(
        { clipPath: [`circle(0 at ${x}px ${y}px)`, `circle(${reach}px at ${x}px ${y}px)`] },
        { duration: 750, easing: "cubic-bezier(0.22, 1, 0.36, 1)", pseudoElement: "::view-transition-new(root)" },
      ),
    () => {},
  );
}

for (const input of document.querySelectorAll<HTMLInputElement>('input[name="theme"]')) {
  input.checked = input.value === wanted;
  input.addEventListener("change", () => spread(input.value, input.parentElement!));
}
if (wanted !== "volt") wear(wanted);

startLyrics(document.querySelector("#lyrics")!);
void findRelease();
