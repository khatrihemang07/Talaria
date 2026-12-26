/** Every module screen the interface knows. A module appears only if the engine lists it. */
import type { UiModule } from '../lib/modules/types';
import { apply } from './apply';
import { mail } from './mail';
import { money } from './money';
import { resume } from './resume';

export const registry: UiModule[] = [mail, apply, money, resume];
