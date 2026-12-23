import type { ReactNode } from "react";
import { SectionTitle, SwitchRow } from "../../components/ui";
import type { Settings } from "../../lib/api";
import { saveSettings } from "../../lib/saveSettings";
import { useSettings } from "../../stores/settings";

/** Two columns where there is room. */
export const columns = "grid items-start gap-x-14 gap-y-9 [grid-template-columns:repeat(auto-fit,minmax(min(100%,400px),1fr))]";

export const useSave = () => saveSettings;

export function Section({ title, more, children }: { title: string; more?: ReactNode; children: ReactNode }) {
  return (
    <section aria-label={title} className="min-w-0 [&>div:first-child]:mb-0">
      <SectionTitle more={more}>{title}</SectionTitle>
      {children}
    </section>
  );
}

type Flag = { [K in keyof Settings]: Settings[K] extends boolean ? K : never }[keyof Settings];

export function Toggle({ name, label, hint, disabled }: { name: Flag; label: string; hint?: string; disabled?: boolean }) {
  const checked = useSettings((s) => s[name]);
  const save = useSave();
  return <SwitchRow label={label} hint={hint} disabled={disabled} checked={checked} onChange={(on) => save({ [name]: on })} />;
}
