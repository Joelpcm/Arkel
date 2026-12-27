import { describe, expect, it } from 'vitest';
import * as rules from './rules';

const CRATE =
	'(SupplyCrateClassString="SupplyCrate_Level03_C",MinItemSets=1,ItemSets=((MinNumItems=1,ItemEntries=((EntryWeight=1.0,ItemClassStrings=("A_C","B, (x)_C"),ItemsWeights=(1.0,2.0)))),(SetWeight=0.5)),Odd=(1,2))';

describe('lists of the game', () => {
	it('are written as they were read', () => {
		for (const line of [CRATE, '(DinoNameTag=Bronto,X=)', '"Rex_C"', '5', '()', '(a,(b))']) {
			expect(rules.write(rules.parse(line))).toBe(line);
		}
		expect(rules.write(rules.parse('( A = 1 , B = ( "x" , "y" ) )'))).toBe('(A=1,B=("x","y"))');
	});
	it('do not hang with broken text', () => {
		for (const line of ['(', '((', '(a', '("a', ')', '(a=', '(=)', '']) rules.parse(line);
	});
	it('are read by field', () => {
		const crate = rules.parse(CRATE);
		expect(rules.text(crate, 'supplycrateclassstring')).toBe('SupplyCrate_Level03_C');
		const [set] = rules.items(crate, 'ItemSets');
		const [entry] = rules.items(set, 'ItemEntries');
		expect(rules.items(entry, 'ItemClassStrings')).toEqual(['"A_C"', '"B, (x)_C"']);
	});
	it('change one field and keep the others', () => {
		const node = rules.parse('(ClassName="A_C",Odd=1,Multiplier=2)');
		expect(rules.write(rules.put(node, 'Multiplier', '3'))).toBe(
			'(ClassName="A_C",Odd=1,Multiplier=3)'
		);
		expect(rules.write(rules.put(node, 'Odd', null))).toBe('(ClassName="A_C",Multiplier=2)');
		expect(rules.write(rules.put(node, 'New', '4'))).toContain(',New=4)');
	});
	it('change the line of a class in its place', () => {
		const lines = ['(C="A_C",M=1)', '( C="B_C", M=1)', '(C="A_C",M=2)'];
		expect(rules.byClass(lines, 'C').size).toBe(2);
		const node = rules.make({ C: '"A_C"', M: '5' });
		expect(rules.change(lines, 'C', 'A_C', node)).toEqual(['(C="A_C",M=5)', '( C="B_C", M=1)']);
		expect(rules.change(lines, 'C', 'A_C', null)).toEqual([lines[1]]);
		expect(rules.change(undefined, 'C', 'A_C', node)).toHaveLength(1);
	});
	it('say what changed', () => {
		expect(rules.difference({ a: ['1'], b: ['1'] }, { b: ['1'], c: ['2'] })).toEqual({
			a: [],
			c: ['2']
		});
	});
});

describe('experience', () => {
	it('is read and written', () => {
		const line = '(ExperiencePointsForLevel[0]=1,ExperiencePointsForLevel[1]=5)';
		expect(rules.readRamp(line)).toEqual([1, 5]);
		expect(rules.writeRamp([1, 5])).toBe(line);
	});
	it('always grows', () => {
		const levels = rules.curve(50, 5, 100, 3);
		expect(levels).toHaveLength(50);
		expect(levels.every((points, index) => index === 0 || points > levels[index - 1])).toBe(true);
		expect(rules.curve(105, 5, 1_000_000, 2).at(-1)).toBe(1_000_000);
		// What a character has at level 100 in the game.
		const total = Array.from({ length: 100 }, (_, level) => rules.engramPoints(level + 1));
		expect(total.reduce((sum, points) => sum + points, 0)).toBe(3144);
		expect(rules.engramPoints(400)).toBe(100);
	});
});

describe('spawn areas', () => {
	const pack = (...names: string[]) =>
		rules.make({ EntryWeight: '1', NPCsToSpawnStrings: rules.list(names.map(rules.quote)) });
	it('keep a limit for each creature', () => {
		let area = rules.make({ NPCSpawnEntriesContainerClassString: '"Beach_C"' });
		area = rules.putGroups(area, [pack('Dodo_C', 'Dodo_C'), pack('Rex_C')]);
		expect(rules.creaturesOf(area)).toEqual(['Dodo_C', 'Rex_C']);
		area = rules.putLimit(area, 'Rex_C', '0.01');
		area = rules.putGroups(area, [pack('Rex_C'), pack('Trike_C')]);
		expect(rules.write(rules.get(area, 'NPCSpawnLimits')!)).toBe(
			'((NPCClassString="Rex_C",MaxPercentageOfDesiredNumToAllow=0.01),(NPCClassString="Trike_C",MaxPercentageOfDesiredNumToAllow=0.1))'
		);
	});
	it('need only names to be removed', () => {
		const area = rules.putGroups([], [pack('Rex_C')], false);
		expect(rules.write(rules.get(area, 'NPCSpawnLimits')!)).toBe('((NPCClassString="Rex_C"))');
	});
});

it('percentages', () => {
	expect(['0.07', '', '1'].map(rules.toPercent)).toEqual(['7', '', '100']);
	expect(['7', '', '100'].map(rules.fromPercent)).toEqual(['0.07', '', '1']);
});
