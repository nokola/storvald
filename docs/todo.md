TODO --	Implement thinking animations + text for claude thinking.
	Use D:\Repos\GitHub\storvald\assets\claude_anim\manifest.json and hardcode stuff from there into code, referencing the svg-s. No need to load the manifest at runtime.

    "Compacting" group shows a single animation and repeats it, for Compacting only

    For thinking: 
	All the other groups are treated the same - they show for the thinking, switch at random:
    show min 6 sec. some svg-s are 1.2s for example
	if <20 sec, show it twice, otherwise show it once
	

