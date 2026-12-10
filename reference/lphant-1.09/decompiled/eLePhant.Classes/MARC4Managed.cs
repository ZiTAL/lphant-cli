namespace eLePhant.Classes;

public class MARC4Managed : ARC4Managed
{
	public MARC4Managed()
	{
		ignoreBytes = 256;
	}

	public void DiscardNBytes(int n)
	{
		ignoreBytes = n;
		DiscardBytes();
	}
}
