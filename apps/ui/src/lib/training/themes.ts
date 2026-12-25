/** The themes of puzzles as Lichess names them, in the words of the app and in groups to choose from (FR-TAC-03). */

import type { ThemeResultsDto as ThemeResults } from '#lib/bindings.ts';
import { m } from '#lib/paraglide/messages.js';

export type { ThemeResults };

/** In the order in which they are shown. */
const GROUPS: readonly { name: string; themes: Readonly<Record<string, string>> }[] = [
	{
		name: m.training_group_tactics(),
		themes: {
			fork: m.theme_fork(),
			pin: m.theme_pin(),
			skewer: m.theme_skewer(),
			discoveredAttack: m.theme_discovered_attack(),
			discoveredCheck: m.theme_discovered_check(),
			doubleCheck: m.theme_double_check(),
			hangingPiece: m.theme_hanging_piece(),
			trappedPiece: m.theme_trapped_piece(),
			sacrifice: m.theme_sacrifice(),
			deflection: m.theme_deflection(),
			attraction: m.theme_attraction(),
			clearance: m.theme_clearance(),
			interference: m.theme_interference(),
			intermezzo: m.theme_intermezzo(),
			xRayAttack: m.theme_x_ray_attack(),
			capturingDefender: m.theme_capturing_defender(),
			zugzwang: m.theme_zugzwang(),
			quietMove: m.theme_quiet_move(),
			collinearMove: m.theme_collinear_move(),
			promotion: m.theme_promotion(),
			underPromotion: m.theme_under_promotion(),
			enPassant: m.theme_en_passant(),
			castling: m.theme_castling()
		}
	},
	{
		name: m.training_group_mate_in(),
		themes: {
			mate: m.theme_mate(),
			mateIn1: m.theme_mate_in1(),
			mateIn2: m.theme_mate_in2(),
			mateIn3: m.theme_mate_in3(),
			mateIn4: m.theme_mate_in4(),
			mateIn5: m.theme_mate_in5()
		}
	},
	{
		name: m.training_group_attack(),
		themes: {
			kingsideAttack: m.theme_kingside_attack(),
			queensideAttack: m.theme_queenside_attack(),
			attackingF2F7: m.theme_attacking_f2_f7(),
			exposedKing: m.theme_exposed_king(),
			advancedPawn: m.theme_advanced_pawn(),
			defensiveMove: m.theme_defensive_move()
		}
	},
	{
		name: m.training_group_endgames(),
		themes: {
			pawnEndgame: m.theme_pawn_endgame(),
			knightEndgame: m.theme_knight_endgame(),
			bishopEndgame: m.theme_bishop_endgame(),
			rookEndgame: m.theme_rook_endgame(),
			queenEndgame: m.theme_queen_endgame(),
			queenRookEndgame: m.theme_queen_rook_endgame()
		}
	},
	{
		name: m.training_group_mates(),
		themes: {
			backRankMate: m.theme_back_rank_mate(),
			smotheredMate: m.theme_smothered_mate(),
			anastasiaMate: m.theme_anastasia_mate(),
			arabianMate: m.theme_arabian_mate(),
			balestraMate: m.theme_balestra_mate(),
			blindSwineMate: m.theme_blind_swine_mate(),
			bodenMate: m.theme_boden_mate(),
			cornerMate: m.theme_corner_mate(),
			doubleBishopMate: m.theme_double_bishop_mate(),
			dovetailMate: m.theme_dovetail_mate(),
			epauletteMate: m.theme_epaulette_mate(),
			hookMate: m.theme_hook_mate(),
			killBoxMate: m.theme_kill_box_mate(),
			morphysMate: m.theme_morphys_mate(),
			operaMate: m.theme_opera_mate(),
			pillsburysMate: m.theme_pillsburys_mate(),
			swallowstailMate: m.theme_swallowstail_mate(),
			triangleMate: m.theme_triangle_mate(),
			vukovicMate: m.theme_vukovic_mate()
		}
	},
	{
		name: m.training_group_phases(),
		themes: {
			opening: m.theme_opening(),
			middlegame: m.theme_middlegame(),
			endgame: m.theme_endgame()
		}
	},
	{
		name: m.training_group_goals(),
		themes: {
			crushing: m.theme_crushing(),
			advantage: m.theme_advantage(),
			equality: m.theme_equality()
		}
	},
	{
		name: m.training_group_length(),
		themes: {
			oneMove: m.theme_one_move(),
			short: m.theme_short(),
			long: m.theme_long(),
			veryLong: m.theme_very_long()
		}
	},
	{
		name: m.training_group_other(),
		themes: {
			master: m.theme_master(),
			masterVsMaster: m.theme_master_vs_master(),
			superGM: m.theme_super_gm()
		}
	}
];

const NAMES = new Map(GROUPS.flatMap(({ themes }) => Object.entries(themes)));

/** What a theme is called. One that Lichess has added since is written as it is there, in separate words. */
export function themeName(theme: string): string {
	const name = NAMES.get(theme);
	if (name) return name;
	const words = theme.replaceAll(/([a-z\d])([A-Z])/g, '$1 $2').toLowerCase();
	return words.charAt(0).toUpperCase() + words.slice(1);
}

export interface ThemeGroup {
	name: string;
	themes: ThemeResults[];
}

/** The themes in their groups, without the groups that have none. */
export function grouped(themes: readonly ThemeResults[]): ThemeGroup[] {
	const byTheme = new Map(themes.map((results) => [results.theme, results]));
	const groups = GROUPS.map(({ name, themes }) => ({
		name,
		themes: Object.keys(themes).flatMap((theme) => byTheme.get(theme) ?? [])
	}));
	groups.at(-1)!.themes.push(...themes.filter(({ theme }) => !NAMES.has(theme)));
	return groups.filter(({ themes }) => themes.length > 0);
}

/** How many of the puzzles were solved, in percent. Only all of them are 100. */
export const percentSolved = ({ attempts, solved }: { attempts: number; solved: number }): number =>
	attempts === 0 ? 0 : Math.floor((100 * solved) / attempts);
