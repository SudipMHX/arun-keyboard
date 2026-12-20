import type { LucideIcon } from "lucide-react";
import {
  BookOpen,
  Command,
  Info,
  Keyboard,
  LayoutDashboard,
  Languages,
  Mic,
  Palette,
  SlidersHorizontal,
  Sparkles,
  Wrench,
} from "lucide-react";
import { getThemeDisplayName } from "../themes/registry";
import type { StudioSectionId } from "../types/arun";

interface StudioNavItem {
  id: StudioSectionId;
  label: string;
  icon: LucideIcon;
  ready: boolean;
}

const STUDIO_SECTIONS: StudioNavItem[] = [
  { id: "dashboard", label: "Dashboard", icon: LayoutDashboard, ready: true },
  { id: "general", label: "General", icon: SlidersHorizontal, ready: true },
  { id: "phonetic", label: "Phonetic Typing", icon: Languages, ready: true },
  { id: "layouts", label: "Keyboard Layouts", icon: Keyboard, ready: true },
  { id: "prediction", label: "Next-Word Prediction", icon: Sparkles, ready: true },
  { id: "voice", label: "Voice Typing", icon: Mic, ready: true },
  { id: "appearance", label: "Appearance Studio", icon: Palette, ready: true },
  { id: "shortcuts", label: "Shortcuts", icon: Command, ready: true },
  { id: "dictionary", label: "Dictionary", icon: BookOpen, ready: true },
  { id: "tools", label: "Tools", icon: Wrench, ready: true },
  { id: "about", label: "About ARUN", icon: Info, ready: true },
];

interface SidebarNavProps {
  activeSection: StudioSectionId;
  onSelectSection: (section: StudioSectionId) => void;
  activeThemeId?: string;
}

export function SidebarNav({
  activeSection,
  onSelectSection,
  activeThemeId = "liquid-glass",
}: SidebarNavProps) {
  const activeThemeName = getThemeDisplayName(activeThemeId);
  return (
    <aside
      aria-label="Settings Studio Navigation"
      className="arun-glass flex w-64 shrink-0 flex-col rounded-2xl p-3"
    >
      <div className="mb-3 px-2.5 pt-1">
        <p className="text-[11px] font-semibold tracking-wider text-[var(--arun-text-muted)] uppercase">
          Settings Studio
        </p>
      </div>

      <nav className="flex flex-1 flex-col gap-1 overflow-y-auto pr-0.5">
        {STUDIO_SECTIONS.map((item) => {
          const Icon = item.icon;
          const isActive = activeSection === item.id;
          return (
            <button
              key={item.id}
              type="button"
              onClick={() => onSelectSection(item.id)}
              aria-current={isActive ? "page" : undefined}
              className={`group flex w-full items-center justify-between rounded-xl px-2.5 py-2 text-left text-sm font-medium transition-colors focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-[var(--arun-accent)] ${
                isActive
                  ? "arun-accent-pill"
                  : "text-[var(--arun-text-primary)] hover:bg-[var(--arun-bg-hover)]"
              }`}
            >
              <span className="flex items-center gap-2.5 truncate">
                <Icon
                  className={`h-4 w-4 shrink-0 ${
                    isActive
                      ? "text-white"
                      : "text-[var(--arun-text-muted)] group-hover:text-[var(--arun-accent)]"
                  }`}
                />
                <span className="truncate">{item.label}</span>
              </span>
            </button>
          );
        })}
      </nav>

      <div className="mt-3 rounded-xl border border-[var(--arun-border)] bg-[var(--arun-bg-elevated)] px-3 py-2.5 text-xs text-[var(--arun-text-muted)]">
        <p
          data-testid="sidebar-active-theme"
          className="font-semibold text-[var(--arun-text-secondary)]"
        >
          Theme: {activeThemeName}
        </p>
        <p className="mt-0.5">অরুণ : ARUN Desktop</p>
      </div>
    </aside>
  );
}
