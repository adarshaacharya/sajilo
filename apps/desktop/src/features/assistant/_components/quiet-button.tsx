/** A button that is only words: pause, cancel, remove everything. */
export function QuietButton({
  className = "text-text-muted",
  ...props
}: React.ComponentProps<"button">) {
  return (
    <button
      type="button"
      {...props}
      className={`min-h-7 shrink-0 px-1.5 text-[10px] hover:text-text ${className}`}
    />
  );
}
