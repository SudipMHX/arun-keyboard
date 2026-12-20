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
import type { StudioSectionId } from "../types/arun";

interface StudioNavItem {
  id: StudioSectionId;
  label: string;
  icon: LucideIcon;
  ready: boolean;
}

const STUDIO_SECTIONS: StudioNavItem[] = [
  { id: "dashboard", label: "Dashboard", icon: LayoutDashboard, ready: true },
  { id: "general", label: "General", icon: SlidersHorizontal, ready: false },
  { id: "phonetic", label: "Phonetic Typing", icon: Languages, ready: false },
  { id: "layouts", label: "Keyboard Layouts", icon: Keyboard, ready: false },
  { id: "prediction", label: "Next-Word Prediction", icon: Sparkles, ready: false },
  { id: "voice", label: "Voice Typing", icon: Mic, ready: false },
  { id: "appearance", label: "Appearance Studio", icon: Palette, ready: false },
  { id: "shortcuts", label: "Shortcuts", icon: Command, ready: false },
  { id: "dictionary", label: "Dictionary", icon: BookOpen, ready: false },
  { id: "tools", label: "Tools", icon: Wrench, ready: false },
  { id: "about", label: "About ARUN", icon: Info, ready: false },
];

interface SidebarNavProps {
  activeSection: StudioSectionId;
  onSelectSection: (section: StudioSectionId) => void;
}

export function SidebarNav({ activeSection, onSelectSection }: SidebarNavProps) {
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
                  : item.ready
                    ? "text-[var(--arun-text-primary)] hover:bg-[var(--arun-bg-hover)]"
                    : "text-[var(--arun-text-secondary)] hover:bg-[var(--arun-bg-hover)]"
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
              {!item.ready && (
                <span
                  className={`ml-2 shrink-0 rounded-full px-1.5 py-0.5 text-[10px] font-semibold ${
                    isActive
                      ? "bg-white/20 text-white"
                      : "border border-[var(--arun-border)] bg-[var(--arun-bg-elevated)] text-[var(--arun-text-muted)]"
                  }`}
                >
                  Phase 6
                </span>
              )}
            </button>
          );
        })}
      </nav>

      <div className="mt-3 rounded-xl border border-[var(--arun-border)] bg-[var(--arun-bg-elevated)] px-3 py-2.5 text-xs text-[var(--arun-text-muted)]">
        <p className="font-semibold text-[var(--arun-text-secondary)]">
          Theme: Sunrise Glass
        </p>
        <p className="mt-0.5">Phase 1 Foundation Shell</p>
      </div>
    </aside>
  );
}
