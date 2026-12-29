import { Icon, type IconName } from "../../../shared/components/icon";

/** What a Directory row is (a number, a service, an office), at its start. */
export function DirectoryIcon({ name, urgent = false }: { name: IconName; urgent?: boolean }) {
  return (
    <span
      className={`flex size-7 shrink-0 items-center justify-center rounded-lg ${
        urgent
          ? "bg-[color-mix(in_srgb,#c76a5a_14%,transparent)] text-[color-mix(in_srgb,#c76a5a_86%,white)]"
          : "bg-surface-hover text-text-secondary"
      }`}
    >
      <Icon name={name} className="size-3.5" />
    </span>
  );
}
