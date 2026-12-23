/** The mark of assets/brand in the Accent showing. */
export function Logo({ className = "h-5" }: { className?: string }) {
  return (
    <svg viewBox="40 110 430 290" fill="currentColor" aria-hidden className={`w-auto shrink-0 text-accent ${className}`}>
      {[
        [60, 316],
        [93, 286],
        [126, 252],
        [159, 214],
        [192, 170],
      ].map(([x, y]) => (
        <rect key={x} x={x} y={y} width={20} height={360 - y} rx={10} />
      ))}
      <circle cx={323} cy={262} r={98} />
      <circle cx={398} cy={304} r={56} />
      <rect x={225} y={262} width={98} height={98} />
    </svg>
  );
}
