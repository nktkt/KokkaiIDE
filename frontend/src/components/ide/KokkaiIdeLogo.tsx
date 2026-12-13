interface KokkaiIdeLogoProps {
  className?: string;
}

export function KokkaiIdeLogo({ className = 'w-6 h-6' }: KokkaiIdeLogoProps) {
  return (
    <svg
      xmlns="http://www.w3.org/2000/svg"
      viewBox="0 0 100 100"
      fill="none"
      className={className}
      aria-hidden="true"
    >
      <rect width="100" height="100" rx="20" fill="#0d1117" />
      <path
        d="M50 18 L66 44 H34 L50 18 Z"
        stroke="#58a6ff"
        strokeWidth="5"
        strokeLinejoin="round"
        fill="rgba(88,166,255,0.18)"
      />
      <path
        d="M22 44 H78 V74 H22 Z"
        stroke="#e6edf3"
        strokeWidth="5"
        strokeLinejoin="round"
      />
      <line x1="36" y1="44" x2="36" y2="74" stroke="#58a6ff" strokeWidth="3.5" />
      <line x1="50" y1="44" x2="50" y2="74" stroke="#e3b341" strokeWidth="3.5" />
      <line x1="64" y1="44" x2="64" y2="74" stroke="#2dd4bf" strokeWidth="3.5" />
      <line x1="18" y1="74" x2="82" y2="74" stroke="#e6edf3" strokeWidth="5" strokeLinecap="round" />
    </svg>
  );
}
