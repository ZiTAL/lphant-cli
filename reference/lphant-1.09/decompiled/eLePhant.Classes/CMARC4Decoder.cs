using System.Security.Cryptography;

namespace eLePhant.Classes;

public class CMARC4Decoder
{
	public SymmetricAlgorithm algorithm;

	public ICryptoTransform decryptor;

	public byte[] LastKey;

	public CMARC4Decoder(byte[] key)
	{
		algorithm = new MARC4Managed();
		algorithm.Key = key;
		decryptor = algorithm.CreateDecryptor();
		LastKey = key;
	}

	public byte[] Decript(byte[] data)
	{
		byte[] array = new byte[data.Length];
		decryptor.TransformBlock(data, 0, data.Length, array, 0);
		return array;
	}

	public byte[] DecriptFinal(byte[] data)
	{
		return decryptor.TransformFinalBlock(data, 0, data.Length);
	}
}
