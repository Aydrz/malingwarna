interface BrandEmblemProps {
  size?: number;
}

export function BrandEmblem({ size = 24 }: BrandEmblemProps) {
  return (
    <svg
      width={size}
      height={size}
      viewBox="0 0 256 256"
      fill="none"
      aria-hidden="true"
      className="shrink-0"
    >
      <path
        data-part="frame"
        fill="var(--text-primary)"
        d="M20 60 H102 V108 H68 V188 H148 V154 H196 V236 H20 Z"
      />
      <path
        data-part="swatch"
        fill="var(--accent-primary)"
        d="M136 20 H236 V120 H136 Z"
      />
    </svg>
  );
}
