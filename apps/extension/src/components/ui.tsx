import { forwardRef, type ButtonHTMLAttributes, type InputHTMLAttributes } from 'react';
import * as SwitchPrimitives from '@radix-ui/react-switch';
import type { AppIcon } from './icons';
import { cn } from '@/lib/utils';

/* Small controls shared by the popup and the settings page, drawn like the
   desktop app's (apps/desktop/src/components/ui). */

const focusRing =
  'focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring focus-visible:ring-offset-2 focus-visible:ring-offset-background';

type ButtonProps = ButtonHTMLAttributes<HTMLButtonElement> & {
  variant?: 'primary' | 'outline' | 'ghost';
};

export const Button = forwardRef<HTMLButtonElement, ButtonProps>(function Button(
  { className, variant = 'primary', type = 'button', ...props },
  ref,
) {
  return (
    <button
      ref={ref}
      type={type}
      className={cn(
        'inline-flex h-9 shrink-0 items-center justify-center gap-2 whitespace-nowrap rounded-md px-3.5 text-sm font-medium transition-colors disabled:pointer-events-none disabled:opacity-50',
        focusRing,
        variant === 'primary' && 'bg-primary text-primary-foreground hover:bg-primary/90',
        variant === 'outline' && 'border bg-card hover:bg-accent hover:text-accent-foreground',
        variant === 'ghost' && 'hover:bg-accent hover:text-accent-foreground',
        className,
      )}
      {...props}
    />
  );
});

/** A square icon button with a border, like the actions on the app's download cards. */
export function IconButton({
  icon: Icon,
  label,
  className,
  bordered = true,
  ...props
}: ButtonHTMLAttributes<HTMLButtonElement> & { icon: AppIcon; label: string; bordered?: boolean }) {
  return (
    <button
      type="button"
      title={label}
      aria-label={label}
      className={cn(
        'inline-flex h-8 w-8 shrink-0 items-center justify-center rounded-md text-foreground/85 transition-colors hover:bg-accent hover:text-foreground disabled:pointer-events-none disabled:opacity-50',
        bordered && 'border bg-card',
        focusRing,
        className,
      )}
      {...props}
    >
      <Icon className="h-4 w-4" />
    </button>
  );
}

export const Input = forwardRef<HTMLInputElement, InputHTMLAttributes<HTMLInputElement>>(function Input(
  { className, ...props },
  ref,
) {
  return (
    <input
      ref={ref}
      className={cn(
        'flex h-9 w-full min-w-0 rounded-md border border-input bg-background px-3 text-sm placeholder:text-muted-foreground disabled:cursor-not-allowed disabled:opacity-50',
        focusRing,
        className,
      )}
      {...props}
    />
  );
});

export function Switch({
  className,
  ...props
}: React.ComponentPropsWithoutRef<typeof SwitchPrimitives.Root>) {
  return (
    <SwitchPrimitives.Root
      className={cn(
        'peer inline-flex h-5 w-9 shrink-0 cursor-pointer items-center rounded-full border-2 border-transparent shadow-sm transition-colors disabled:cursor-not-allowed disabled:opacity-50 data-[state=checked]:bg-primary data-[state=unchecked]:bg-input',
        focusRing,
        className,
      )}
      {...props}
    >
      <SwitchPrimitives.Thumb className="pointer-events-none block h-4 w-4 rounded-full bg-background shadow-lg ring-0 transition-transform data-[state=checked]:translate-x-4 data-[state=unchecked]:translate-x-0 rtl:data-[state=checked]:-translate-x-4" />
    </SwitchPrimitives.Root>
  );
}

/** A progress bar in the app's colours: amber while data flows, teal when done, grey when waiting. */
export function ProgressBar({ value, status }: { value: number | null; status: string }) {
  const tone =
    status === 'completed'
      ? 'bg-success'
      : status === 'failed'
        ? 'bg-destructive'
        : status === 'downloading'
          ? 'bg-flow'
          : 'bg-muted-foreground/50';
  return (
    <div className="relative h-1.5 w-full overflow-hidden rounded-full bg-track">
      {value === null ? (
        <div
          className={cn(
            'h-full rounded-full',
            tone,
            status === 'downloading' ? 'animate-[indeterminate_1.5s_ease-in-out_infinite]' : 'w-1/4',
          )}
        />
      ) : (
        <div className={cn('h-full rounded-full transition-[width] duration-300', tone)} style={{ width: `${value}%` }} />
      )}
    </div>
  );
}
