/** Every module screen the interface knows. A module appears only if the engine lists it. */
import type { UiModule } from '../lib/modules/types';
import { apply } from './apply';
import { money } from './money';
import { real } from './real';
import { resume } from './resume';

/** The real ones and the samples, for the Sandbox. */
export const registry: UiModule[] = [...real, apply, money, resume];
