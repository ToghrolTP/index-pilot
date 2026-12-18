import type { HTMLAttributes, QRLEventHandlerMulti, QwikJSX } from '@builder.io/qwik';
import type { MdElevatedButton } from '@material/web/button/elevated-button.js';
import type { MdFilledButton } from '@material/web/button/filled-button.js';
import type { MdFilledTonalButton } from '@material/web/button/filled-tonal-button.js';
import type { MdOutlinedButton } from '@material/web/button/outlined-button.js';
import type { MdTextButton } from '@material/web/button/text-button.js';
import type { MdAssistChip } from '@material/web/chips/assist-chip.js';
import type { MdChipSet } from '@material/web/chips/chip-set.js';
import type { MdFilterChip } from '@material/web/chips/filter-chip.js';
import type { MdSuggestionChip } from '@material/web/chips/suggestion-chip.js';
import type { MdDialog } from '@material/web/dialog/dialog.js';
import type { MdDivider } from '@material/web/divider/divider.js';
import type { MdElevation } from '@material/web/elevation/elevation.js';
import type { MdFab } from '@material/web/fab/fab.js';
import type { MdFocusRing } from '@material/web/focus/md-focus-ring.js';
import type { MdIcon } from '@material/web/icon/icon.js';
import type { MdFilledIconButton } from '@material/web/iconbutton/filled-icon-button.js';
import type { MdFilledTonalIconButton } from '@material/web/iconbutton/filled-tonal-icon-button.js';
import type { MdIconButton } from '@material/web/iconbutton/icon-button.js';
import type { MdOutlinedIconButton } from '@material/web/iconbutton/outlined-icon-button.js';
import type { MdBadge } from '@material/web/labs/badge/badge.js';
import type { MdElevatedCard } from '@material/web/labs/card/elevated-card.js';
import type { MdFilledCard } from '@material/web/labs/card/filled-card.js';
import type { MdOutlinedCard } from '@material/web/labs/card/outlined-card.js';
import type { MdListItem } from '@material/web/list/list-item.js';
import type { MdList } from '@material/web/list/list.js';
import type { MdCircularProgress } from '@material/web/progress/circular-progress.js';
import type { MdLinearProgress } from '@material/web/progress/linear-progress.js';
import type { MdRipple } from '@material/web/ripple/ripple.js';
import type { MdPrimaryTab } from '@material/web/tabs/primary-tab.js';
import type { MdSecondaryTab } from '@material/web/tabs/secondary-tab.js';
import type { MdTabs } from '@material/web/tabs/tabs.js';

type MdButtonAttrs<T extends Element> = HTMLAttributes<T> & {
  disabled?: boolean;
  softDisabled?: boolean;
  'soft-disabled'?: boolean;
  trailingIcon?: boolean;
  'trailing-icon'?: boolean;
  hasIcon?: boolean;
  'has-icon'?: boolean;
  href?: string;
  target?: '_blank' | '_parent' | '_self' | '_top' | '';
  download?: string;
  type?: 'button' | 'submit' | 'reset';
  slot?: string;
  autofocus?: boolean;
};

type MdIconButtonAttrs<T extends Element> = HTMLAttributes<T> & {
  disabled?: boolean;
  softDisabled?: boolean;
  'soft-disabled'?: boolean;
  toggle?: boolean;
  selected?: boolean;
  flipIconInRtl?: boolean;
  'flip-icon-in-rtl'?: boolean;
  ariaLabelSelected?: string;
  'aria-label-selected'?: string;
  href?: string;
  target?: '_blank' | '_parent' | '_self' | '_top' | '';
  type?: 'button' | 'submit' | 'reset';
  slot?: string;
};

type MdProgressAttrs<T extends Element> = HTMLAttributes<T> & {
  value?: number;
  max?: number;
  indeterminate?: boolean;
  fourColor?: boolean;
  'four-color'?: boolean;
  buffer?: number;
  slot?: string;
};

declare module '@builder.io/qwik' {
  namespace QwikJSX {
    interface IntrinsicElements {
      'md-filled-button': MdButtonAttrs<MdFilledButton>;
      'md-filled-tonal-button': MdButtonAttrs<MdFilledTonalButton>;
      'md-elevated-button': MdButtonAttrs<MdElevatedButton>;
      'md-outlined-button': MdButtonAttrs<MdOutlinedButton>;
      'md-text-button': MdButtonAttrs<MdTextButton>;

      'md-icon-button': MdIconButtonAttrs<MdIconButton>;
      'md-filled-icon-button': MdIconButtonAttrs<MdFilledIconButton>;
      'md-filled-tonal-icon-button': MdIconButtonAttrs<MdFilledTonalIconButton>;
      'md-outlined-icon-button': MdIconButtonAttrs<MdOutlinedIconButton>;

      'md-fab': HTMLAttributes<MdFab> & {
        variant?: 'surface' | 'primary' | 'secondary' | 'tertiary';
        size?: 'small' | 'medium' | 'large';
        label?: string;
        lowered?: boolean;
        disabled?: boolean;
        slot?: string;
      };

      'md-icon': HTMLAttributes<MdIcon> & {
        slot?: string;
      };

      'md-chip-set': HTMLAttributes<MdChipSet> & {
        slot?: string;
      };
      'md-assist-chip': HTMLAttributes<MdAssistChip> & {
        label?: string;
        elevated?: boolean;
        disabled?: boolean;
        softDisabled?: boolean;
        hasIcon?: boolean;
        'has-icon'?: boolean;
        href?: string;
        slot?: string;
      };
      'md-filter-chip': HTMLAttributes<MdFilterChip> & {
        label?: string;
        elevated?: boolean;
        selected?: boolean;
        removable?: boolean;
        disabled?: boolean;
        softDisabled?: boolean;
        hasIcon?: boolean;
        'has-icon'?: boolean;
        slot?: string;
      };
      'md-suggestion-chip': HTMLAttributes<MdSuggestionChip> & {
        label?: string;
        elevated?: boolean;
        disabled?: boolean;
        softDisabled?: boolean;
        hasIcon?: boolean;
        'has-icon'?: boolean;
        slot?: string;
      };

      'md-dialog': HTMLAttributes<MdDialog> & {
        open?: boolean;
        quick?: boolean;
        type?: 'alert';
        noFocusTrap?: boolean;
        'no-focus-trap'?: boolean;
        onOpen$?: QRLEventHandlerMulti<Event, MdDialog>;
        onOpened$?: QRLEventHandlerMulti<Event, MdDialog>;
        onClose$?: QRLEventHandlerMulti<Event, MdDialog>;
        onClosed$?: QRLEventHandlerMulti<Event, MdDialog>;
        onCancel$?: QRLEventHandlerMulti<Event, MdDialog>;
      };

      'md-divider': HTMLAttributes<MdDivider> & {
        inset?: boolean;
        insetStart?: boolean;
        'inset-start'?: boolean;
        insetEnd?: boolean;
        'inset-end'?: boolean;
        slot?: string;
      };

      'md-elevation': HTMLAttributes<MdElevation> & {
        slot?: string;
      };

      'md-focus-ring': HTMLAttributes<MdFocusRing> & {
        inward?: boolean;
        visible?: boolean;
        for?: string;
        slot?: string;
      };

      'md-ripple': HTMLAttributes<MdRipple> & {
        disabled?: boolean;
        for?: string;
        slot?: string;
      };

      'md-list': HTMLAttributes<MdList> & {
        slot?: string;
      };
      'md-list-item': HTMLAttributes<MdListItem> & {
        type?: 'text' | 'button' | 'link';
        disabled?: boolean;
        href?: string;
        target?: '_blank' | '_parent' | '_self' | '_top' | '';
        slot?: string;
      };

      'md-linear-progress': MdProgressAttrs<MdLinearProgress>;
      'md-circular-progress': MdProgressAttrs<MdCircularProgress>;

      'md-tabs': HTMLAttributes<MdTabs> & {
        activeTabIndex?: number;
        'active-tab-index'?: number;
        autoActivate?: boolean;
        'auto-activate'?: boolean;
        slot?: string;
      };
      'md-primary-tab': HTMLAttributes<MdPrimaryTab> & {
        active?: boolean;
        inlineIcon?: boolean;
        'inline-icon'?: boolean;
        hasIcon?: boolean;
        'has-icon'?: boolean;
        iconOnly?: boolean;
        'icon-only'?: boolean;
        slot?: string;
      };
      'md-secondary-tab': HTMLAttributes<MdSecondaryTab> & {
        active?: boolean;
        hasIcon?: boolean;
        'has-icon'?: boolean;
        iconOnly?: boolean;
        'icon-only'?: boolean;
        slot?: string;
      };

      'md-filled-card': HTMLAttributes<MdFilledCard> & { slot?: string };
      'md-elevated-card': HTMLAttributes<MdElevatedCard> & { slot?: string };
      'md-outlined-card': HTMLAttributes<MdOutlinedCard> & { slot?: string };

      'md-badge': HTMLAttributes<MdBadge> & {
        value?: string;
        slot?: string;
      };
    }
  }
}

export type _EnsureModule = QwikJSX.IntrinsicElements;
