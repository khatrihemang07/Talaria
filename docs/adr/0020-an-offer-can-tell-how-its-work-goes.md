# An offer can tell how its work goes

ADR 0008 lets one module ask another for something, and the asker hears once, at the end. A resume takes minutes and costs money, and it is made for a job: the job's live view showed nothing meanwhile, and its AI cost left the resume out.

So the work of an offer may now report progress: a step in words for the user, or dollars of AI just spent. The asker passes a listener when it asks (`ask_heard`), and the giver says things through `Tell`, taken on the thread its work runs on. This extends ADR 0008 and changes none of its rules: it goes only along a link the user turned on, carries no more than the asker is shown, never comes after the answer or past the time limit, and nothing is heard without a listener. The listener must not call back into the giver.

What is heard is not the answer: money was spent whether or not anything is handed over, so the asker keeps it even when it has given up on the answer. A request that fails or times out reports no cost, so none is added.

The alternative was to have the asker read the giver's record of requests. That ties the two modules' stores together and says nothing of the steps.
