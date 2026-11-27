import React from "react";

interface ProgressRingProps {
  value: number;
  max: number;
  label: string;
  sublabel?: string;
  size?: number;
  colorVar?: string;
}

/** Custom lightweight SVG progress ring (zero third-party charting bloat). */
export const ProgressRing: React.FC<ProgressRingProps> = ({
  value,
  max,
  label,
  sublabel,
  size = 96,
  colorVar = "var(--md-sys-color-primary)",
}) => {
  const stroke = 8;
  const radius = (size - stroke) / 2;
  const circumference = 2 * Math.PI * radius;
  const pct = max > 0 ? Math.max(0, Math.min(1, value / max)) : 0;
  const dashOffset = circumference * (1 - pct);

  return (
    <div
      className="relative inline-flex items-center justify-center"
      style={{ width: size, height: size }}
      role="img"
      aria-label={`${label} de ${max}`}
    >
      <svg width={size} height={size} className="-rotate-90">
        <circle
          cx={size / 2}
          cy={size / 2}
          r={radius}
          fill="none"
          stroke="var(--md-sys-color-surface-container-high)"
          strokeWidth={stroke}
        />
        <circle
          cx={size / 2}
          cy={size / 2}
          r={radius}
          fill="none"
          stroke={colorVar}
          strokeWidth={stroke}
          strokeLinecap="round"
          strokeDasharray={circumference}
          strokeDashoffset={dashOffset}
        />
      </svg>
      <div className="absolute flex flex-col items-center justify-center text-center">
        <span className="tabular-nums text-lg font-bold leading-tight">
          {label}
        </span>
        {sublabel && (
          <span className="text-[10px] opacity-70 leading-tight">
            {sublabel}
          </span>
        )}
      </div>
    </div>
  );
};

interface WeightBarProps {
  evaluatedPct: number;
}

/** Custom lightweight SVG horizontal bar for evaluated vs pending percentage. */
export const WeightDistributionBar: React.FC<WeightBarProps> = ({
  evaluatedPct,
}) => {
  const clamped = Math.max(0, Math.min(100, evaluatedPct));
  return (
    <svg
      viewBox="0 0 100 6"
      className="w-full h-2 rounded-full overflow-hidden"
      role="img"
      aria-label={`${clamped}% evaluado`}
    >
      <rect
        x="0"
        y="0"
        width="100"
        height="6"
        rx="3"
        fill="var(--md-sys-color-surface-container-high)"
      />
      <rect
        x="0"
        y="0"
        width={clamped}
        height="6"
        rx="3"
        fill="var(--md-sys-color-primary)"
      />
    </svg>
  );
};
