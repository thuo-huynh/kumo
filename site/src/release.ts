/** The newest release's files, so a button downloads at once. Without them the links go to the Releases page. */
export interface Release {
  tag_name: string;
  assets: { name: string; size: number; browser_download_url: string }[];
}

const ENDS = { setup: "-setup.exe", portable: "-portable.zip" };

export function pointToRelease(root: ParentNode, { tag_name, assets }: Release) {
  for (const [build, end] of Object.entries(ENDS)) {
    const file = assets.find(({ name }) => name.endsWith(end));
    if (!file) continue;
    for (const link of root.querySelectorAll<HTMLAnchorElement>(`[data-download="${build}"]`)) link.href = file.browser_download_url;
    for (const size of root.querySelectorAll(`[data-size="${build}"]`)) size.textContent = `${end.slice(-4)}, ${Math.round(file.size / 1e6)} MB`;
  }
  for (const version of root.querySelectorAll("[data-version]")) version.textContent = tag_name.replace(/^v/, "");
}

export async function findRelease() {
  const answer = await fetch("https://api.github.com/repos/thuo-huynh/kumo/releases/latest").catch(() => null);
  if (answer?.ok) pointToRelease(document, await answer.json());
}
