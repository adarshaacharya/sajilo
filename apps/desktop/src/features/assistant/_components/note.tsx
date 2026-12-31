/** The keyboard's ring for whatever is pressed inside. */
export const RINGS =
  "[&_button:focus-visible]:outline-2 [&_button:focus-visible]:outline-offset-2 [&_button:focus-visible]:outline-accent-mark";

/** The quiet line under the one button, with what else there is to press. */
export function Note({
  className = "mt-[9px]",
  role,
  children,
}: {
  className?: string;
  role?: "status";
  children: React.ReactNode;
}) {
  return (
    <p
      role={role}
      className={`flex min-h-5 flex-wrap justify-center gap-x-2 gap-y-0.5 text-center text-[11px] leading-5 text-text-muted ${RINGS} ${className}`}
    >
      {children}
    </p>
  );
}

/** Something to press inside a note. */
export function NoteButton(props: React.ComponentProps<"button">) {
  return (
    <button
      type="button"
      {...props}
      className="text-text-secondary underline decoration-current/40 underline-offset-2 hover:text-text"
    />
  );
}
