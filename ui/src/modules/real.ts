/** The screens of the modules the real app has. One is added here when it stops being a sample. */
import type { UiModule } from '../lib/modules/types';
import { apply } from './apply';
import { mail } from './mail';
import { money } from './money';
import { resume } from './resume';

export const real: UiModule[] = [mail, apply, money, resume];
