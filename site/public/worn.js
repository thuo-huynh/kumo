// The variables saved by src/look.ts. Its own file, because the page allows no inline scripts.
try {
  const { base, variables } = JSON.parse(localStorage.getItem("kumo-look"));
  document.documentElement.dataset.theme = base;
  for (const name in variables) document.documentElement.style.setProperty(name, variables[name]);
} catch {}
