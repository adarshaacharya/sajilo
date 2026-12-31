/** An answer being read out. */
export function Talking() {
  return (
    <span className="flex h-3.5 items-center gap-0.5" aria-hidden="true">
      {[0, -200, -370].map((delay) => (
        <i
          key={delay}
          className="h-full w-[2.5px] animate-[assistant-talk_500ms_ease-in-out_infinite_alternate] rounded-[2px] bg-accent-mark"
          style={{ animationDelay: `${delay}ms` }}
        />
      ))}
    </span>
  );
}
